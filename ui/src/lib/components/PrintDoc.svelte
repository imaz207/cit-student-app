<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { api, enableMockMode, toApiError } from '../api';
  import {
    AR_MONTHS,
    ATTENDANCE_LABELS,
    clampPercent,
    countdownAr,
    daysUntilPortalDate,
    fmtNum,
    fmtText,
    formatDateObj,
    formatPanelLines,
    initials,
    parsePortalDate,
    planAvailability,
    planStateKey,
    planStateLabel,
    splitSlot,
    weekdayAr,
  } from '../format';
  import type { CachedData, Exam, PdfResult, TimetableCell } from '../types';

  let {
    section,
    token,
    themeOverride = null,
    android = false,
    onDone,
    onError,
  }: {
    section: string;
    token: string;
    themeOverride?: 'light' | 'dark' | null;
    android?: boolean;
    onDone?: (res: PdfResult | null) => void;
    onError?: (message: string) => void;
  } = $props();

  const TITLES: Record<string, string> = {
    dashboard: 'الملخص الدراسي',
    timetable: 'جدول المحاضرات',
    exams: 'جدول الامتحانات',
    courses: 'المقررات الدراسية',
    transcript: 'كشف الدرجات',
    plan: 'الخطة الدراسية',
    contact: 'الرسائل والتواصل',
    result: 'النتيجة',
  };

  const generatedAt = new Date();
  const pad2 = (n: number): string => (n < 10 ? `0${n}` : `${n}`);
  const generatedLabel = `${formatDateObj(generatedAt)}، ${pad2(generatedAt.getHours())}:${pad2(generatedAt.getMinutes())}`;

  function initialTheme(override: 'light' | 'dark' | null = null): 'light' | 'dark' {
    if (override === 'dark' || override === 'light') return override;
    try {
      const q = new URLSearchParams(location.search).get('theme');
      if (q === 'dark' || q === 'light') return q;
      const saved = localStorage.getItem('cit.theme');
      if (saved === 'dark' || saved === 'light') return saved;
    } catch {
      /* ignore */
    }
    return typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches
      ? 'dark'
      : 'light';
  }

  let cached = $state<CachedData | null>(null);
  let error = $state<string | null>(null);
  let ready = $state(false);
  let showPhoto = $state(true);
  let viewportMeta: HTMLMetaElement | null = null;
  let previousViewport: string | null = null;

  // Android WebView prints the page using its current layout width. Pinning the
  // viewport to the physical A4 content width (at 96 CSS px/inch, minus the
  // native print margins) makes the printed document fill the page instead of
  // being scaled down into a narrow column.
  const androidPrintWidth = (): number => (section === 'timetable' ? 1049 : 721);
  // svelte-ignore state_referenced_locally
  let theme = $state<'light' | 'dark'>(initialTheme(themeOverride));

  const title = $derived(TITLES[section] ?? 'مستند');
  const dash = $derived(cached?.dashboard ?? null);
  const profile = $derived(dash?.profile ?? null);
  const studentName = $derived(profile?.fullName || cached?.account?.displayName || '');
  const studentId = $derived(profile?.studentId || cached?.account?.studentId || '');
  const department = $derived(profile?.department || cached?.account?.department || '');
  const term = $derived(profile?.term || cached?.account?.term || '');
  const photo = $derived(cached?.photoDataUrl && showPhoto ? cached.photoDataUrl : null);
  const sectionStatus = $derived(cached?.statuses.find((s) => s.section === section) ?? null);

  const dashMetrics = $derived(
    (dash?.metrics ?? []).filter((m) => !(m.label.includes('غياب') || m.label.includes('نسبة'))),
  );
  const absence = $derived.by(() => {
    const t = dash?.metricsTyped;
    if (!t || t.absencePercent == null) return null;
    const p = t.absencePercent;
    const level = p >= 25 ? 'danger' : p >= 15 ? 'warn' : 'ok';
    return { percent: p, hours: t.absenceHours, level };
  });

  const resultState = $derived.by(() => {
    const st = sectionStatus;
    const msg = st?.message?.trim();
    if (st?.status === 'blocked') {
      return {
        title: 'النتيجة محجوبة مؤقتاً',
        message:
          msg ||
          'لا تسمح المنظومة بعرض النتيجة حالياً. قد يتطلب ذلك استكمال متطلبات مثل استبيان تقييم المقرر.',
      };
    }
    if (st?.status === 'unavailable') {
      return { title: 'النتيجة غير متاحة حالياً', message: msg || 'لم تُتح النتيجة من المنظومة بعد.' };
    }
    if (st?.status === 'failed') {
      return { title: 'تعذّر جلب النتيجة', message: msg || 'تعذّر جلب صفحة النتيجة من المنظومة.' };
    }
    return {
      title: 'لم تُعلن النتيجة بعد',
      message: msg || 'ستظهر النتيجة هنا تلقائياً فور إعلانها وتحديث البيانات.',
    };
  });

  onMount(() => {
    void (async () => {
      try {
        if (import.meta.env.DEV && new URLSearchParams(location.search).has('mock')) {
          enableMockMode();
        }
        for (const el of [document.documentElement, document.body]) {
          el.classList.add('print-mode');
          el.classList.toggle('print-dark', theme === 'dark');
          el.classList.toggle('print-light', theme === 'light');
        }
        document.documentElement.dataset.theme = theme;
        try {
          showPhoto = localStorage.getItem('cit.showPhoto') !== '0';
        } catch {
          showPhoto = true;
        }
        if (android) {
          viewportMeta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
          if (viewportMeta) {
            previousViewport = viewportMeta.getAttribute('content');
            viewportMeta.setAttribute(
              'content',
              `width=${androidPrintWidth()}, initial-scale=1.0`,
            );
          }
        }
        cached = await api.getCached();
      } catch {
        error = 'تعذّر تحميل البيانات لإنشاء المستند.';
      }
      await tick();
      try {
        await document.fonts.ready;
      } catch {
        /* ignore */
      }
      await Promise.all(
        Array.from(document.images).map((img) =>
          img.complete
            ? Promise.resolve()
            : new Promise<void>((resolve) => {
                img.onload = () => resolve();
                img.onerror = () => resolve();
              }),
        ),
      );
      ready = true;
      await tick();
      // Let the Android WebView re-layout with the A4 viewport before printing.
      await new Promise((resolve) => setTimeout(resolve, android ? 260 : 100));
      if (android) {
        try {
          const res = await api.printReady(token);
          if (res) onDone?.(res);
          else onError?.('تعذّر إنشاء ملف PDF. حاول مرة أخرى.');
        } catch (e) {
          onError?.(toApiError(e).message);
        }
      } else {
        try {
          await api.printReady(token);
        } catch {
          /* probe / mock mode */
        }
      }
    })();
  });

  onDestroy(() => {
    for (const el of [document.documentElement, document.body]) {
      el.classList.remove('print-mode', 'print-dark', 'print-light');
    }
    document.documentElement.dataset.theme = initialTheme(null);
    if (viewportMeta && previousViewport !== null) {
      viewportMeta.setAttribute('content', previousViewport);
    }
  });

  function gridCol(cell: TimetableCell, total: number): string {
    if (total === 0) return '2 / span 1';
    const start = Math.max(0, Math.min(cell.startSlot, total - 1));
    const span = Math.max(1, Math.min(cell.span || 1, total - start));
    return `${start + 2} / span ${span}`;
  }

  function cellColor(course: string): string {
    // Mid-tone palette that reads well on both light and dark paper.
    const palette = ['#fb923c', '#38bdf8', '#a78bfa', '#34d399', '#fbbf24', '#f472b6', '#2dd4bf', '#818cf8'];
    let h = 0;
    for (let i = 0; i < course.length; i++) h = (h * 31 + course.charCodeAt(i)) >>> 0;
    return palette[h % palette.length];
  }

  function dateParts(exam: Exam): { day: string; month: string; weekday: string; full: string } | null {
    const d = parsePortalDate(exam.date);
    if (!d) return null;
    return {
      day: String(d.getDate()),
      month: AR_MONTHS[d.getMonth()] ?? '',
      weekday: exam.weekday || weekdayAr(d),
      full: formatDateObj(d),
    };
  }

  function daysLabel(exam: Exam): string {
    const days = daysUntilPortalDate(exam.date);
    if (days === null) return '';
    if (days < 0) return 'انتهى';
    return countdownAr(days);
  }

  function textOrNum(text: string, num: number | null | undefined): string {
    const t = (text ?? '').trim();
    if (t.length > 0) return t;
    return num === null || num === undefined ? '—' : fmtNum(num);
  }

  const nextExam = $derived.by(() => {
    const list = cached?.exams?.exams ?? [];
    for (const exam of list) {
      const days = daysUntilPortalDate(exam.date);
      if (days !== null && days >= 0) return { exam, days };
    }
    return null;
  });

  function appStudentName(c: CachedData): string {
    return c.dashboard?.profile.fullName || c.account?.displayName || 'خطة الطالب';
  }
</script>

<div class={{ doc: true, landscape: section === 'timetable', dark: theme === 'dark' }}>
  <header class="doc-head">
    <div class="brand">
      <img class="brand-logo" src="/logo.png" alt="" />
      <div class="brand-text">
        <div class="brand-name">تطبيق الطالب</div>
        <div class="brand-sub">كلية التقنية الصناعية — مصراتة</div>
      </div>
    </div>
    <div class="doc-title-wrap">
      <div class="doc-title">{title}</div>
      {#if term}<div class="doc-term">{term}</div>{/if}
    </div>
  </header>

  <section class="student-strip">
    {#if photo}
      <img class="student-photo" src={photo} alt="" />
    {:else}
      <div class="student-photo student-photo-fallback">{initials(studentName || 'طالب')}</div>
    {/if}
    <div class="student-main">
      <div class="student-name">{fmtText(studentName, 'طالب')}</div>
      <div class="student-meta">
        {#if studentId}<span>رقم القيد: <b>{studentId}</b></span>{/if}
        {#if department}<span>{department}</span>{/if}
      </div>
    </div>
    <div class="doc-meta">
      <div>تاريخ الإنشاء</div>
      <b>{generatedLabel}</b>
    </div>
  </section>

  {#if error}
    <div class="doc-empty">{error}</div>
  {:else if !cached || !ready}
    <div class="doc-empty">جارٍ تجهيز المستند…</div>
  {:else if section === 'dashboard'}
    {#if dash && profile}
      {#if dashMetrics.length > 0 || absence}
        <div class="metrics-grid">
          {#each dashMetrics as m, i (m.label + i)}
            <div class="metric-card">
              <div class="metric-value">{fmtText(m.value)}</div>
              <div class="metric-label">{m.label}</div>
            </div>
          {/each}
        </div>
      {/if}
      {#if absence}
        <div class="absence-card">
          <div class="absence-head">
            <div>
              <div class="sec-title">مؤشر الغياب</div>
              {#if absence.hours != null}
                <div class="muted small">{fmtNum(absence.hours)} ساعة غياب من إجمالي المحاضرات المسجلة</div>
              {/if}
            </div>
            <div class="absence-value {absence.level}">{fmtNum(absence.percent)}%</div>
          </div>
          <div class="bar"><span class="fill {absence.level}" style="width: {clampPercent(absence.percent)}%"></span></div>
        </div>
      {/if}
      <div class="two-col">
        <div class="panel">
          <div class="sec-title">البيانات الشخصية</div>
          <table class="kv">
            <tbody>
              {#each dash.personal ?? [] as p, i (p.label + i)}
                <tr><th>{p.label}</th><td>{fmtText(p.value)}</td></tr>
              {/each}
              {#if profile.email}<tr><th>البريد الإلكتروني</th><td class="ltr">{profile.email}</td></tr>{/if}
              {#if profile.phone}<tr><th>الهاتف</th><td class="ltr">{profile.phone}</td></tr>{/if}
            </tbody>
          </table>
        </div>
        <div class="panel-col">
          {#each dash.panels ?? [] as panel, i (panel.title + i)}
            {let lines = $derived(formatPanelLines(panel.text))}
            {#if panel.title || lines.length > 0}
              <div class="panel">
                {#if panel.title}<div class="sec-title">{panel.title}</div>{/if}
                {#each lines as line, li (li)}
                  <p class="panel-line">{line}</p>
                {/each}
              </div>
            {/if}
          {/each}
        </div>
      </div>
    {:else}
      <div class="doc-empty">لا تتوفر بيانات الرئيسية.</div>
    {/if}
  {:else if section === 'timetable'}
    {#if cached.timetable && cached.timetable.slots.length > 0 && cached.timetable.days.length > 0}
      {let t = $derived(cached.timetable!)}
      <div class="tt" style="grid-template-columns: 58px repeat({t.slots.length}, minmax(0, 1fr));">
        <div class="tt-corner">اليوم / الوقت</div>
        {#each t.slots as slot, si (si)}
          {let parts = $derived(splitSlot(slot))}
          <div class="tt-time" style="grid-column: {si + 2}; grid-row: 1;">
            <b>{parts[0]}</b>
            {#if parts[1]}<span>{parts[1]}</span>{/if}
          </div>
        {/each}
        {#each t.days as d, di (d.day + di)}
          <div class="tt-day" style="grid-column: 1; grid-row: {di + 2};">{fmtText(d.day)}</div>
          {#each d.cells as cell, ci (cell.startSlot + '-' + ci)}
            {#if cell.entries.length > 0}
              <div class="tt-cell" style="grid-column: {gridCol(cell, t.slots.length)}; grid-row: {di + 2};">
                {#each cell.entries as entry, ei (ei)}
                  <div class="tt-entry" style="border-inline-start-color: {cellColor(entry.course)};">
                    <div class="tt-course">{fmtText(entry.course)}</div>
                    {#if entry.kind || entry.groupRoom}
                      <div class="tt-tags">{[entry.kind, entry.groupRoom].filter(Boolean).join(' • ')}</div>
                    {/if}
                    {#each entry.details as line, li (li)}
                      <div class="tt-detail">{line}</div>
                    {/each}
                  </div>
                {/each}
              </div>
            {/if}
          {/each}
        {/each}
      </div>
      <div class="tt-legend">المحاضرات ملونة حسب المقرر — الأيام في العمود الأيمن والأوقات في الصف العلوي.</div>
    {:else}
      <div class="doc-empty">لا تتوفر بيانات جدول المحاضرات.</div>
    {/if}
  {:else if section === 'exams'}
    {#if cached.exams && cached.exams.exams.length > 0}
      {#if nextExam}
        {let up = $derived(nextExam!)}
        {let upParts = $derived(dateParts(up.exam))}
        <div class="hero-card">
          <div>
            <div class="hero-kicker">الامتحان القادم</div>
            <div class="hero-title">{fmtText(up.exam.courseName)}</div>
            <div class="hero-sub">
              {#if up.exam.courseCode}<span class="tag">{up.exam.courseCode}</span>{/if}
              <span>{fmtText(up.exam.dayLabel)}</span>
              {#if upParts}<span>{upParts.weekday} — {upParts.full}</span>{/if}
            </div>
          </div>
          <div class="hero-side">
            <div class="hero-big">{countdownAr(up.days)}</div>
            {#if upParts}<div class="hero-side-sub">{upParts.day} {upParts.month}</div>{/if}
          </div>
        </div>
      {/if}
      <table class="tbl">
        <thead>
          <tr>
            <th class="col-narrow">#</th>
            <th>المقرر</th>
            <th>الرمز</th>
            <th>اليوم</th>
            <th>التاريخ</th>
            <th>المتبقي</th>
          </tr>
        </thead>
        <tbody>
          {#each cached.exams.exams as exam, i (i)}
            {let parts = $derived(dateParts(exam))}
            <tr>
              <td class="col-narrow">{exam.index ?? i + 1}</td>
              <td class="strong">{fmtText(exam.courseName)}</td>
              <td class="ltr">{fmtText(exam.courseCode)}</td>
              <td>{parts ? parts.weekday : fmtText(exam.dayLabel)}</td>
              <td>{parts ? parts.full : fmtText(exam.dayLabel)}</td>
              <td>{daysLabel(exam)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if cached.exams.warnings.length > 0}
        <div class="note-box">
          <b>ملاحظات من المنظومة:</b>
          {#each cached.exams.warnings as w, i (i)}
            <div>{w}</div>
          {/each}
        </div>
      {/if}
    {:else}
      <div class="doc-empty">
        {fmtText(cached.exams?.message, 'لا توجد امتحانات مجدولة أو لم يُنشر الجدول بعد.')}
      </div>
    {/if}
  {:else if section === 'courses'}
    {#if cached.courses && cached.courses.courses.length > 0}
      {#each cached.courses.courses as c (c.key)}
        <article class="course">
          <div class="course-head">
            <div>
              <div class="course-name">{fmtText(c.name)}</div>
              <div class="course-meta">
                <span class="tag">{c.code}</span>
                {#if c.unitsText}<span>{c.unitsText}</span>{/if}
                {#if c.theoryGroup}<span>المجموعة النظرية: <b>{c.theoryGroup}</b></span>{/if}
                {#if c.practicalGroup}<span>المجموعة العملية: <b>{c.practicalGroup}</b></span>{/if}
              </div>
            </div>
          </div>

          {#if c.attendanceStats.length > 0}
            <div class="att-row">
              {#each c.attendanceStats as st, i (i)}
                <div class="att-box">
                  <div class="att-top">
                    <span>{fmtText(st.label)}</span>
                    <b>{fmtText(st.percentText)}</b>
                  </div>
                  <div class="att-nums">
                    {#if st.registeredHours != null}<span>مسجلة: {st.registeredHours}</span>{/if}
                    {#if st.present != null}<span>حضور: {st.present}</span>{/if}
                    {#if st.absent != null}<span>غياب: {st.absent}</span>{/if}
                    {#if st.unrecorded != null}<span>غير مرصودة: {st.unrecorded}</span>{/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}

          {#if c.coursework.length > 0}
            <div class="sub-label">أعمال الفصل</div>
            <table class="tbl">
              <thead>
                <tr>
                  <th class="col-narrow">#</th>
                  <th>البند</th>
                  <th>النوع</th>
                  <th>الدرجة العظمى</th>
                  <th>الدرجة المحصلة</th>
                </tr>
              </thead>
              <tbody>
                {#each c.coursework as item (item.index)}
                  <tr>
                    <td class="col-narrow">{item.index}</td>
                    <td class="strong">{fmtText(item.title)}</td>
                    <td>{fmtText(item.kind)}</td>
                    <td>{textOrNum(item.maxText, item.maxScore)}</td>
                    <td class="strong">{textOrNum(item.earnedText, item.earnedScore)}</td>
                  </tr>
                {/each}
              </tbody>
              {#if c.courseworkTotal}
                <tfoot>
                  <tr>
                    <td colspan="3">المجموع</td>
                    <td>{textOrNum(c.courseworkTotal.maxText, c.courseworkTotal.maxScore)}</td>
                    <td>{textOrNum(c.courseworkTotal.earnedText, c.courseworkTotal.earnedScore)}</td>
                  </tr>
                </tfoot>
              {/if}
            </table>
          {/if}

          {#if c.lectures.length > 0}
            <div class="sub-label">المحاضرات ({c.lectures.length})</div>
            <table class="tbl tbl-compact">
              <thead>
                <tr>
                  <th class="col-narrow">#</th>
                  <th>المحاضرة</th>
                  <th>التاريخ</th>
                  <th>النوع</th>
                  <th>الساعات</th>
                  <th>الحالة</th>
                  <th>ملاحظات</th>
                </tr>
              </thead>
              <tbody>
                {#each c.lectures as lec (lec.index)}
                  <tr>
                    <td class="col-narrow">{lec.index}</td>
                    <td class="strong">{fmtText(lec.title)}</td>
                    <td>{fmtText(lec.date)}</td>
                    <td>{fmtText(lec.kind)}</td>
                    <td>{fmtText(lec.hoursText || fmtNum(lec.hours))}</td>
                    <td>{ATTENDANCE_LABELS[lec.attendance] ?? lec.attendance}</td>
                    <td>{fmtText(lec.notes)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </article>
      {/each}
    {:else}
      <div class="doc-empty">لا توجد مقررات مسجلة في هذا الفصل.</div>
    {/if}
  {:else if section === 'transcript'}
    {#if cached.transcript && cached.transcript.summary}
      {let tr = $derived(cached.transcript!)}
      {let s = $derived(tr.summary)}
      <div class="hero-card">
        <div>
          <div class="hero-kicker">كشف الدرجات</div>
          <div class="hero-title">{fmtText(tr.studentName, studentName || 'طالب')}</div>
          <div class="hero-sub">
            {#if tr.studentId}<span class="tag">{tr.studentId}</span>{/if}
            {#if tr.major}<span>{tr.major}</span>{/if}
          </div>
        </div>
        <div class="hero-side">
          <div class="hero-side-label">المعدل التراكمي</div>
          <div class="hero-big">
            {s.finalGpaText?.trim() ? s.finalGpaText : s.finalGpa != null ? fmtNum(s.finalGpa) : '—'}
          </div>
        </div>
      </div>

      <div class="metrics-grid">
        {#if s.registeredCourses != null}
          <div class="metric-card"><div class="metric-value">{fmtNum(s.registeredCourses)}</div><div class="metric-label">مقررات مسجلة</div></div>
        {/if}
        {#if s.completedCourses != null}
          <div class="metric-card"><div class="metric-value">{fmtNum(s.completedCourses)}</div><div class="metric-label">مقررات مكتملة</div></div>
        {/if}
        {#if s.registeredUnits != null}
          <div class="metric-card"><div class="metric-value">{fmtNum(s.registeredUnits)}</div><div class="metric-label">وحدات مسجلة</div></div>
        {/if}
        {#if s.completedUnits != null}
          <div class="metric-card"><div class="metric-value">{fmtNum(s.completedUnits)}</div><div class="metric-label">وحدات مكتملة</div></div>
        {/if}
      </div>

      {#if s.pairs.length > 0}
        <div class="pairs">
          {#each s.pairs as p, i (p.label + i)}
            <div class="pair"><span>{p.label}</span><b>{fmtText(p.value)}</b></div>
          {/each}
        </div>
      {/if}

      {#each tr.terms as termItem, ti (termItem.name + ti)}
        <section class="term-block">
          <div class="term-head">
            <div class="term-name">{fmtText(termItem.name, 'فصل دراسي')}</div>
            <div class="muted small">{termItem.courses.length} مقررات</div>
          </div>
          {#if termItem.note}<div class="note-box">{termItem.note}</div>{/if}
          {#if termItem.courses.length > 0}
            <table class="tbl">
              <thead>
                <tr>
                  <th class="col-narrow">#</th>
                  <th>الرمز</th>
                  <th>المقرر</th>
                  <th>الوحدات</th>
                  <th>التقدير</th>
                  <th>النقاط</th>
                </tr>
              </thead>
              <tbody>
                {#each termItem.courses as c (c.index + '-' + c.code)}
                  <tr>
                    <td class="col-narrow">{c.index}</td>
                    <td class="ltr">{fmtText(c.code)}</td>
                    <td class="strong">{fmtText(c.name)}</td>
                    <td>{fmtText(c.unitsText || fmtNum(c.units))}</td>
                    <td>{fmtText(c.grade)}</td>
                    <td>{fmtText(c.pointsText || fmtNum(c.points))}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else if !termItem.note}
            <p class="muted small">لا توجد مقررات مسجلة في هذا الفصل.</p>
          {/if}
        </section>
      {/each}
    {:else}
      <div class="doc-empty">لا تتوفر بيانات كشف الدرجات.</div>
    {/if}
  {:else if section === 'plan'}
    {#if cached.plan && !cached.plan.empty}
      {let plan = $derived(cached.plan!)}
      <div class="hero-card">
        <div>
          <div class="hero-kicker">الخطة الدراسية</div>
          {#if plan.identity.length > 0}
            <div class="hero-sub">
              {#each plan.identity as p, i (p.label + i)}
                <span><span class="muted">{p.label}:</span> <b>{fmtText(p.value)}</b></span>
              {/each}
            </div>
          {:else}
            <div class="hero-title">{appStudentName(cached!)}</div>
          {/if}
        </div>
        <div class="hero-side">
          <div class="hero-side-label">نسبة الإنجاز</div>
          <div class="hero-big">
            {plan.completionPercent != null ? `${fmtNum(plan.completionPercent, 1)}%` : fmtText(plan.completionText, '—')}
          </div>
        </div>
      </div>
      <div class="bar bar-wide"><span class="fill ok" style="width: {clampPercent(plan.completionPercent)}%"></span></div>
      <div class="plan-foot muted small">
        {#if plan.completionText}<span>{plan.completionText}</span>{/if}
        {#if plan.remainingText}<span>{plan.remainingText}</span>{/if}
      </div>

      {#if plan.stats.length > 0}
        <div class="metrics-grid">
          {#each plan.stats as m, i (m.label + i)}
            <div class="metric-card"><div class="metric-value">{fmtText(m.value)}</div><div class="metric-label">{m.label}</div></div>
          {/each}
        </div>
      {/if}

      <table class="tbl">
        <thead>
          <tr>
            <th class="col-narrow">#</th>
            <th>الرمز</th>
            <th>المقرر</th>
            <th>الإتمام</th>
            <th>الإتاحة</th>
            <th>الحالة</th>
          </tr>
        </thead>
        <tbody>
          {#each plan.items as it (it.index + '-' + it.code)}
            {let k = $derived(planStateKey(it.state))}
            {let avail = $derived(planAvailability(it))}
            <tr>
              <td class="col-narrow">{it.index}</td>
              <td class="ltr">{fmtText(it.code)}</td>
              <td class="strong">{fmtText(it.name)}</td>
              <td>{fmtText(it.completion)}</td>
              <td>{avail.text}</td>
              <td>{planStateLabel(it.state)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <div class="doc-empty">
        {fmtText(cached.plan?.emptyMessage, 'لا تتوفر بيانات الخطة الدراسية لهذا القسم.')}
      </div>
    {/if}
  {:else if section === 'contact'}
    {#if cached.contact && cached.contact.messages.length > 0}
      {#each cached.contact.messages as m, i (i)}
        <article class="msg-card">
          <div class="msg-head">
            <b>{fmtText(m.from, 'رسالة')}</b>
            {#if m.author}<span class="tag">{m.author}</span>{/if}
            {#each m.meta as meta, mi (mi)}<span class="tag">{meta}</span>{/each}
          </div>
          <div class="msg-body">{fmtText(m.body, '—')}</div>
        </article>
      {/each}
    {:else}
      <div class="doc-empty">لا توجد رسائل تواصل من الكلية حتى الآن.</div>
    {/if}
  {:else if section === 'result'}
    {#if cached.result && (cached.result.title.trim().length > 0 || cached.result.excerpt.trim().length > 0)}
      <div class="hero-card">
        <div>
          <div class="hero-kicker">النتيجة</div>
          <div class="hero-title">{fmtText(cached.result.title, 'النتيجة')}</div>
          {#each formatPanelLines(cached.result.excerpt) as line, i (i)}
            <p class="panel-line">{line}</p>
          {/each}
        </div>
      </div>
    {:else}
      <div class="doc-empty">
        <div class="empty-title">{resultState.title}</div>
        <p>{resultState.message}</p>
      </div>
    {/if}
  {/if}

  <footer class="doc-foot">
    <span>تطبيق الطالب — كلية التقنية الصناعية مصراتة</span>
    <span>{title} • {generatedLabel}</span>
  </footer>
</div>

<style>
  .doc {
    /* Light theme palette (default) */
    --p-bg: #ffffff;
    --p-text: #1f2328;
    --p-body: #3c4653;
    --p-muted: #5c6672;
    --p-faint: #8a929c;
    --p-border: #e8e1d7;
    --p-line: #eee7dc;
    --p-soft: #fbf9f6;
    --p-soft-2: #f6ede4;
    --p-card: #ffffff;
    --p-row-alt: #fcfaf7;
    --p-accent: #c2410c;
    --p-accent-bar: #d9520a;
    --p-accent-soft: #fff1e6;
    --p-accent-border: #f5d6bf;
    --p-accent-text: #9a3d0c;
    --p-th-text: #5b4636;
    --p-hero-bg: linear-gradient(135deg, #fff8f1 0%, #ffe9d6 100%);
    --p-hero-border: #f5d6bf;
    --p-hero-title: #2b1c10;
    --p-hero-sub: #7a5a43;
    --p-hero-panel: rgba(255, 255, 255, 0.7);
    --p-hero-panel-border: #f3d3ba;
    --p-hero-label: #8a5a3a;
    --p-att-bg: #fbf6f0;
    --p-att-border: #f0e2d2;
    --p-note-bg: #eef4fd;
    --p-note-border: #d7e4f8;
    --p-note-text: #1d4f9c;
    --p-tt-cell: #faf8f5;
    --p-tt-day: #fff1e6;
    --p-tt-day-border: #f5d6bf;
    --p-bar-bg: #f1ece5;
    --p-ok: #15803d;
    --p-warn: #a15c07;
    --p-danger: #c62a2a;
    --p-metric-top: #f59e6b;
    --p-photo-ring: #f0dcc6;

    direction: rtl;
    color: var(--p-text);
    background: var(--p-bg);
    font-family: 'Tajawal', 'Segoe UI', Tahoma, sans-serif;
    font-size: 10pt;
    line-height: 1.65;
    padding: 0;
    -webkit-print-color-adjust: exact;
    print-color-adjust: exact;
  }

  /* Dark theme palette (matches the app's dark mode) */
  .doc.dark {
    page: dark;
    --p-bg: #15171b;
    --p-text: #e9ebee;
    --p-body: #cdd3db;
    --p-muted: #a2aab5;
    --p-faint: #7c8591;
    --p-border: #2c313a;
    --p-line: #2a2f37;
    --p-soft: #1b1e24;
    --p-soft-2: #242932;
    --p-card: #1b1e24;
    --p-row-alt: #181b20;
    --p-accent: #fb923c;
    --p-accent-bar: #fb923c;
    --p-accent-soft: rgba(251, 146, 60, 0.14);
    --p-accent-border: rgba(251, 146, 60, 0.3);
    --p-accent-text: #fdba74;
    --p-th-text: #d7dce3;
    --p-hero-bg: linear-gradient(135deg, #262b33 0%, #1b1e24 60%, #22262d 100%);
    --p-hero-border: #343a45;
    --p-hero-title: #ffffff;
    --p-hero-sub: #c9d0d8;
    --p-hero-panel: rgba(255, 255, 255, 0.07);
    --p-hero-panel-border: rgba(255, 255, 255, 0.1);
    --p-hero-label: #cbd2da;
    --p-att-bg: #1f232a;
    --p-att-border: #2c313a;
    --p-note-bg: rgba(124, 178, 255, 0.12);
    --p-note-border: rgba(124, 178, 255, 0.26);
    --p-note-text: #9cc4ff;
    --p-tt-cell: #1a1d22;
    --p-tt-day: rgba(251, 146, 60, 0.14);
    --p-tt-day-border: rgba(251, 146, 60, 0.3);
    --p-bar-bg: #2a2f37;
    --p-ok: #4ade80;
    --p-warn: #fbbf24;
    --p-danger: #f87171;
    --p-metric-top: #fb923c;
    --p-photo-ring: #3a414c;
  }

  /* ------------------------------------------------------------- header */
  .doc-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding-bottom: 10px;
    border-bottom: 2.5px solid var(--p-accent-bar);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .brand-logo {
    width: 44px;
    height: 44px;
    border-radius: 12px;
  }
  .brand-name {
    font-size: 15pt;
    font-weight: 800;
    line-height: 1.3;
    color: var(--p-text);
  }
  .brand-sub {
    font-size: 8.5pt;
    color: var(--p-muted);
  }
  .doc-title-wrap {
    text-align: left;
  }
  .doc-title {
    font-size: 17pt;
    font-weight: 800;
    line-height: 1.3;
    color: var(--p-accent);
  }
  .doc-term {
    font-size: 9pt;
    font-weight: 600;
    color: var(--p-muted);
  }

  .student-strip {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 12px;
    padding: 9px 12px;
    border-radius: 12px;
    background: var(--p-soft);
    border: 1px solid var(--p-border);
    break-inside: avoid;
  }
  .student-photo {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    object-fit: cover;
    border: 2px solid var(--p-card);
    box-shadow: 0 0 0 1px var(--p-photo-ring);
    flex: none;
  }
  .student-photo-fallback {
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #ffffff;
    font-weight: 800;
    font-size: 12pt;
  }
  .student-main {
    flex: 1;
    min-width: 0;
  }
  .student-name {
    font-size: 12.5pt;
    font-weight: 800;
    line-height: 1.4;
    color: var(--p-text);
  }
  .student-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
    font-size: 8.5pt;
    color: var(--p-muted);
  }
  .doc-meta {
    flex: none;
    text-align: left;
    font-size: 8pt;
    color: var(--p-faint);
    line-height: 1.5;
  }
  .doc-meta b {
    display: block;
    font-size: 9pt;
    color: var(--p-text);
    font-weight: 700;
  }

  /* ------------------------------------------------------------ shared */
  .metrics-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
    margin-top: 12px;
    break-inside: avoid;
  }
  .metric-card {
    padding: 8px 10px;
    border-radius: 10px;
    background: var(--p-card);
    border: 1px solid var(--p-border);
    border-top: 3px solid var(--p-metric-top);
  }
  .metric-value {
    font-size: 15pt;
    font-weight: 800;
    line-height: 1.25;
    color: var(--p-text);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
  .metric-label {
    font-size: 8pt;
    color: var(--p-muted);
    font-weight: 600;
  }
  .sec-title {
    font-size: 11pt;
    font-weight: 800;
    color: var(--p-text);
    margin-bottom: 6px;
  }
  .muted {
    color: var(--p-muted);
  }
  .small {
    font-size: 8.5pt;
  }
  .strong {
    font-weight: 700;
  }
  .ltr {
    direction: ltr;
    unicode-bidi: plaintext;
  }
  .tag {
    display: inline-block;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--p-accent-soft);
    border: 1px solid var(--p-accent-border);
    color: var(--p-accent-text);
    font-size: 8pt;
    font-weight: 700;
    line-height: 1.6;
  }
  .panel {
    padding: 11px 13px;
    border-radius: 12px;
    background: var(--p-card);
    border: 1px solid var(--p-border);
    break-inside: avoid;
  }
  .panel-line {
    margin: 0 0 3px;
    font-size: 9.5pt;
    line-height: 1.75;
    color: var(--p-body);
  }
  .two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-top: 12px;
    align-items: start;
  }
  .panel-col {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .kv {
    width: 100%;
    border-collapse: collapse;
    font-size: 9pt;
  }
  .kv th {
    text-align: start;
    font-weight: 600;
    color: var(--p-muted);
    padding: 4px 0;
    border-bottom: 1px dashed var(--p-border);
    width: 42%;
  }
  .kv td {
    text-align: start;
    font-weight: 700;
    padding: 4px 0;
    border-bottom: 1px dashed var(--p-border);
    overflow-wrap: anywhere;
    color: var(--p-text);
  }
  .kv tr:last-child th,
  .kv tr:last-child td {
    border-bottom: none;
  }
  .note-box {
    margin: 8px 0;
    padding: 8px 11px;
    border-radius: 10px;
    background: var(--p-note-bg);
    border: 1px solid var(--p-note-border);
    color: var(--p-note-text);
    font-size: 9pt;
    line-height: 1.75;
    break-inside: avoid;
  }
  .doc-empty {
    margin-top: 16px;
    padding: 26px 18px;
    border-radius: 14px;
    border: 1px dashed var(--p-border);
    background: var(--p-soft);
    text-align: center;
    color: var(--p-muted);
    font-size: 10pt;
    line-height: 1.9;
  }
  .empty-title {
    font-size: 12.5pt;
    font-weight: 800;
    color: var(--p-text);
    margin-bottom: 3px;
  }

  /* --------------------------------------------------------- dashboard */
  .absence-card {
    margin-top: 10px;
    padding: 10px 13px;
    border-radius: 12px;
    background: var(--p-card);
    border: 1px solid var(--p-border);
    break-inside: avoid;
  }
  .absence-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 7px;
  }
  .absence-value {
    font-size: 18pt;
    font-weight: 800;
    font-variant-numeric: tabular-nums;
    line-height: 1.1;
  }
  .absence-value.danger {
    color: var(--p-danger);
  }
  .absence-value.warn {
    color: var(--p-warn);
  }
  .absence-value.ok {
    color: var(--p-ok);
  }
  .bar {
    height: 8px;
    border-radius: 999px;
    background: var(--p-bar-bg);
    overflow: hidden;
  }
  .bar-wide {
    margin-top: 8px;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--p-accent-bar);
  }
  .fill.danger {
    background: var(--p-danger);
  }
  .fill.warn {
    background: var(--p-warn);
  }
  .fill.ok {
    background: var(--p-ok);
  }
  .plan-foot {
    display: flex;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 4px 14px;
    margin-top: 5px;
  }

  /* ----------------------------------------------------------- hero card */
  .hero-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-top: 12px;
    padding: 12px 16px;
    border-radius: 14px;
    background: var(--p-hero-bg);
    border: 1px solid var(--p-hero-border);
    break-inside: avoid;
  }
  .hero-kicker {
    font-size: 8.5pt;
    font-weight: 700;
    color: var(--p-accent);
  }
  .hero-title {
    font-size: 14pt;
    font-weight: 800;
    line-height: 1.45;
    color: var(--p-hero-title);
    margin-top: 1px;
  }
  .hero-sub {
    display: flex;
    flex-wrap: wrap;
    gap: 3px 12px;
    margin-top: 4px;
    font-size: 9pt;
    color: var(--p-hero-sub);
  }
  .hero-side {
    flex: none;
    min-width: 110px;
    text-align: center;
    padding: 8px 14px;
    border-radius: 12px;
    background: var(--p-hero-panel);
    border: 1px solid var(--p-hero-panel-border);
  }
  .hero-side-label {
    font-size: 8pt;
    font-weight: 600;
    color: var(--p-hero-label);
  }
  .hero-side-sub {
    font-size: 8.5pt;
    color: var(--p-hero-sub);
  }
  .hero-big {
    font-size: 19pt;
    font-weight: 800;
    line-height: 1.25;
    color: var(--p-accent);
    font-variant-numeric: tabular-nums;
  }

  /* -------------------------------------------------------------- tables */
  .tbl {
    width: 100%;
    border-collapse: collapse;
    margin-top: 8px;
    font-size: 9pt;
    background: var(--p-card);
  }
  .tbl th {
    background: var(--p-soft-2);
    color: var(--p-th-text);
    font-weight: 700;
    font-size: 8.5pt;
    text-align: start;
    padding: 6px 8px;
    border: 1px solid var(--p-line);
    white-space: nowrap;
  }
  .tbl td {
    padding: 6px 8px;
    border: 1px solid var(--p-line);
    vertical-align: top;
    line-height: 1.55;
    overflow-wrap: anywhere;
    color: var(--p-text);
  }
  .tbl tbody tr:nth-child(even) td {
    background: var(--p-row-alt);
  }
  .tbl tfoot td {
    background: var(--p-soft-2);
    font-weight: 800;
    border-top: 1.5px solid var(--p-border);
  }
  .tbl-compact {
    font-size: 8pt;
  }
  .tbl-compact td,
  .tbl-compact th {
    padding: 4px 6px;
  }
  /* Keep date / kind / hours / attendance on one line in lecture tables. */
  .tbl-compact th:nth-child(n + 3):nth-child(-n + 6),
  .tbl-compact td:nth-child(n + 3):nth-child(-n + 6) {
    white-space: nowrap;
  }
  .col-narrow {
    width: 34px;
    min-width: 34px;
    text-align: center !important;
    white-space: nowrap;
    padding-inline: 4px !important;
  }
  .tbl thead {
    display: table-header-group;
  }
  .tbl tr {
    break-inside: avoid;
  }

  /* ------------------------------------------------------------ timetable */
  .doc.landscape {
    font-size: 9pt;
  }
  .tt {
    display: grid;
    gap: 4px;
    margin-top: 12px;
  }
  .tt-corner,
  .tt-time,
  .tt-day {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    background: var(--p-soft-2);
    border: 1px solid var(--p-line);
    border-radius: 7px;
    line-height: 1.3;
    padding: 3px 2px;
  }
  .tt-corner {
    font-size: 7.5pt;
    font-weight: 700;
    color: var(--p-th-text);
  }
  .tt-time b {
    font-size: 8pt;
    color: var(--p-text);
    direction: ltr;
    font-variant-numeric: tabular-nums;
  }
  .tt-time span {
    font-size: 7pt;
    color: var(--p-faint);
    direction: ltr;
    font-variant-numeric: tabular-nums;
  }
  .tt-day {
    font-size: 8.5pt;
    font-weight: 800;
    color: var(--p-text);
    background: var(--p-tt-day);
    border-color: var(--p-tt-day-border);
  }
  .tt-cell {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 3px;
    border-radius: 7px;
    background: var(--p-tt-cell);
    border: 1px solid var(--p-line);
    min-width: 0;
  }
  .tt-entry {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 4px 6px;
    border-radius: 6px;
    background: var(--p-card);
    border: 1px solid var(--p-line);
    border-inline-start: 3px solid var(--p-accent-bar);
    min-width: 0;
  }
  .tt-course {
    font-size: 8pt;
    font-weight: 800;
    line-height: 1.4;
    color: var(--p-text);
    overflow-wrap: anywhere;
  }
  .tt-tags {
    font-size: 7pt;
    font-weight: 600;
    color: var(--p-muted);
  }
  .tt-detail {
    font-size: 7pt;
    color: var(--p-faint);
    line-height: 1.4;
  }
  .tt-legend {
    margin-top: 8px;
    font-size: 8pt;
    color: var(--p-faint);
    text-align: center;
  }

  /* -------------------------------------------------------------- courses */
  .course {
    margin-top: 14px;
    padding: 11px 13px;
    border-radius: 12px;
    border: 1px solid var(--p-border);
    background: var(--p-card);
  }
  .course-head {
    break-after: avoid;
  }
  .course-name {
    font-size: 12pt;
    font-weight: 800;
    color: var(--p-text);
    line-height: 1.45;
  }
  .course-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 12px;
    margin-top: 3px;
    font-size: 8.5pt;
    color: var(--p-muted);
  }
  .course-meta b {
    color: var(--p-text);
  }
  .att-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
  .att-box {
    flex: 1 1 180px;
    padding: 7px 10px;
    border-radius: 9px;
    background: var(--p-att-bg);
    border: 1px solid var(--p-att-border);
  }
  .att-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    font-size: 8.5pt;
    font-weight: 700;
    color: var(--p-muted);
  }
  .att-top b {
    font-size: 11pt;
    color: var(--p-accent);
    font-variant-numeric: tabular-nums;
  }
  .att-nums {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    margin-top: 2px;
    font-size: 7.5pt;
    color: var(--p-faint);
  }
  .sub-label {
    margin-top: 10px;
    font-size: 9.5pt;
    font-weight: 800;
    color: var(--p-th-text);
    break-after: avoid;
  }

  /* ---------------------------------------------------------- transcript */
  .pairs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 26px;
    margin-top: 10px;
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--p-soft);
    border: 1px solid var(--p-border);
    break-inside: avoid;
  }
  .pair {
    display: flex;
    flex-direction: column;
    line-height: 1.45;
    font-size: 8pt;
    color: var(--p-muted);
  }
  .pair b {
    font-size: 9.5pt;
    color: var(--p-text);
  }
  .term-block {
    margin-top: 12px;
  }
  .term-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 10px;
    padding: 5px 10px;
    border-radius: 8px;
    background: var(--p-soft-2);
    border-inline-start: 3px solid var(--p-accent-bar);
    break-after: avoid;
  }
  .term-name {
    font-size: 10.5pt;
    font-weight: 800;
    color: var(--p-text);
  }

  /* ------------------------------------------------------------- contact */
  .msg-card {
    margin-top: 10px;
    padding: 10px 12px;
    border-radius: 11px;
    border: 1px solid var(--p-border);
    background: var(--p-card);
    break-inside: avoid;
  }
  .msg-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px 8px;
    margin-bottom: 5px;
    font-size: 10pt;
  }
  .msg-body {
    font-size: 9.5pt;
    line-height: 1.85;
    color: var(--p-text);
    white-space: pre-line;
  }

  /* -------------------------------------------------------------- footer */
  .doc-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-top: 18px;
    padding-top: 6px;
    border-top: 1px solid var(--p-border);
    font-size: 8pt;
    color: var(--p-faint);
  }

  @media print {
    .doc {
      padding: 0;
    }
    .doc-foot {
      break-inside: avoid;
    }
    .course,
    .term-block {
      break-inside: auto;
    }
    .doc.landscape .doc-head {
      padding-bottom: 6px;
    }
    .doc.landscape .student-strip {
      margin-top: 7px;
      padding: 5px 10px;
    }
    .doc.landscape .student-photo {
      width: 34px;
      height: 34px;
    }
    .doc.landscape .student-name {
      font-size: 11pt;
    }
    .doc.landscape .tt {
      margin-top: 7px;
      gap: 3px;
    }
    .doc.landscape .tt-cell {
      padding: 2px;
    }
    .doc.landscape .tt-entry {
      padding: 3px 5px;
    }
    .doc.landscape .tt-legend {
      margin-top: 4px;
    }
    .doc.landscape .doc-foot {
      margin-top: 6px;
      padding-top: 4px;
    }
  }
</style>
