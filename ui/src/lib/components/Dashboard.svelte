<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../stores/app.svelte';
  import {
    ABSENCE_LEVEL_LABELS,
    fmtNum,
    fmtText,
    formatAnnouncementDate,
    formatPanelLines,
    initials,
  } from '../format';
  import type { Dashboard as DashboardModel, DashboardMetrics, Metric } from '../types';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';
  import TodayStrip from './TodayStrip.svelte';

  onMount(() => {
    if (app.announcements.length === 0 && !app.announcementsSyncing) {
      void app.syncAnnouncements(false);
    }
  });

  const data = $derived<DashboardModel | null>(app.cached?.dashboard ?? null);
  const profile = $derived(data?.profile ?? null);
  const photo = $derived(app.cached?.photoDataUrl ?? null);

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب بياناتك من المنظومة…'
      : app.sectionMessage(
          'dashboard',
          'لم تُجلب بيانات الرئيسية بعد. اضغط تحديث لجلبها من المنظومة.',
        ),
  );

  function fallbackMetrics(t: DashboardMetrics): Metric[] {
    const out: Metric[] = [];
    if (t.gpa != null) out.push({ label: 'المعدل التراكمي', value: fmtNum(t.gpa) });
    if (t.completedUnits != null) out.push({ label: 'الوحدات المنجزة', value: fmtNum(t.completedUnits) });
    if (t.currentCourses != null) out.push({ label: 'المقررات الحالية', value: fmtNum(t.currentCourses) });
    if (t.currentUnits != null) out.push({ label: 'الوحدات الحالية', value: fmtNum(t.currentUnits) });
    if (t.recordedLectures != null) out.push({ label: 'المحاضرات المسجلة', value: fmtNum(t.recordedLectures) });
    return out;
  }

  const absence = $derived.by(() => {
    const r = app.absence;
    const t = data?.metricsTyped;
    const percent = r?.overallPercent ?? t?.absencePercent ?? null;
    const hours = r?.overallHours ?? t?.absenceHours ?? null;
    if (percent == null && !r) return null;
    const threshold = r?.threshold ?? app.study.absenceThreshold;
    let level: 'danger' | 'warn' | 'success';
    if (r) {
      if (r.deprivedCount > 0) level = 'danger';
      else if (r.nearCount > 0) level = 'warn';
      else level = 'success';
    } else if (percent != null) {
      if (percent > threshold) level = 'danger';
      else if (percent >= threshold * 0.8) level = 'warn';
      else level = 'success';
    } else {
      level = 'success';
    }
    const risky = (r?.courses ?? [])
      .filter((c) => c.level === 'deprived' || c.level === 'near')
      .sort((a, b) => (b.worstPercent ?? 0) - (a.worstPercent ?? 0))
      .slice(0, 3);
    return {
      percent,
      hours,
      level,
      threshold,
      deprived: r?.deprivedCount ?? 0,
      near: r?.nearCount ?? 0,
      evaluated: r?.evaluatedCount ?? 0,
      risky,
    };
  });

  const latestAnnouncements = $derived(app.announcements.slice(0, 2));

  function openCourse(key: string): void {
    app.courseFocus = { key, tab: null, nonce: Date.now() };
    app.go('courses');
  }

  const metrics = $derived.by(() => {
    const d = data;
    if (!d) return [];
    const base = d.metrics.length > 0 ? d.metrics : fallbackMetrics(d.metricsTyped);
    if (!absence) return base;
    return base.filter((m) => !(m.label.includes('غياب') || m.label.includes('نسبة')));
  });

  const panelItems = $derived(
    (data?.panels ?? [])
      .map((p) => ({ title: p.title, lines: formatPanelLines(p.text) }))
      .filter((p) => p.lines.length > 0 || p.title.trim().length > 0),
  );

  function greeting(): string {
    const h = new Date().getHours();
    if (h < 12) return 'صباح الخير';
    if (h < 17) return 'طاب يومك';
    return 'مساء الخير';
  }

  function metricIcon(label: string): string {
    if (label.includes('معدل')) return 'award';
    if (label.includes('وحدة')) return 'book';
    if (label.includes('مقرر')) return 'folder';
    if (label.includes('محاضر')) return 'clock';
    if (label.includes('غياب') || label.includes('نسبة')) return 'percent';
    return 'chart';
  }
</script>

<div class="page">
  {#if !data || !profile}
    <div class="card">
      <EmptyState
        icon="home"
        tone={app.syncRunning ? 'accent' : 'warn'}
        title={app.syncRunning ? 'جارٍ جلب البيانات…' : 'لا تتوفر بيانات الرئيسية'}
        message={emptyMessage}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else}
    <section class="hero">
      <div class="hero-main">
        {#if photo && app.showPhoto}
          <img class="hero-photo" src={photo} alt="" />
        {:else}
          <div class="hero-photo hero-photo-fallback">{initials(profile.fullName || 'طالب')}</div>
        {/if}
        <div class="hero-text">
          <div class="hero-hi">{greeting()}</div>
          <h2 class="hero-name">{fmtText(profile.fullName, app.studentName || 'طالب')}</h2>
          <div class="hero-chips">
            {#if profile.studentId}
              <span class="hero-chip"><Icon name="user" size={13} /> {profile.studentId}</span>
            {/if}
            {#if profile.department}
              <span class="hero-chip"><Icon name="cap" size={13} /> {profile.department}</span>
            {/if}
            {#if profile.term}
              <span class="hero-chip"><Icon name="calendar" size={13} /> {profile.term}</span>
            {/if}
          </div>
        </div>
      </div>

      <div class="hero-side">
        {#if data.metricsTyped.currentUnits != null}
          <div class="hero-side-label">وحدات مسجلة هذا الفصل</div>
          <div class="hero-side-value">{fmtNum(data.metricsTyped.currentUnits)}</div>
          <div class="hero-side-foot">
            {#if data.metricsTyped.currentCourses != null}
              مسجّل في {fmtNum(data.metricsTyped.currentCourses)} مقررات
            {:else}
              الفصل الحالي
            {/if}
          </div>
        {:else if profile.term}
          <div class="hero-side-label">الفصل الدراسي</div>
          <div class="hero-side-value hero-side-term">{profile.term}</div>
          <div class="hero-side-foot">مرحباً بك في تطبيق الطالب</div>
        {/if}
      </div>
    </section>

    <TodayStrip />

    {#if metrics.length > 0 || absence}
      <div class="dash-top">
        {#if metrics.length > 0}
          <div class="metrics-area">
            <div class="sec-label">المؤشرات الأكاديمية</div>
            <div class="grid-metrics">
              {#each metrics as m, i (m.label + i)}
                <div class="card stat-card">
                  <div class="stat-icon"><Icon name={metricIcon(m.label)} size={20} /></div>
                  <div class="stat-body">
                    <div class="stat-value">{fmtText(m.value)}</div>
                    <div class="stat-label">{m.label}</div>
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}

        {#if absence}
          <div class="absence-card card">
            <div class="sec-label">مؤشر الغياب والحرمان</div>
            <div class="absence-head">
              <div class="absence-value" style="color: var(--{absence.level})">
                {#if absence.percent != null}{fmtNum(absence.percent)}%{:else}—{/if}
              </div>
              <div class="absence-meta">
                {#if absence.hours != null}
                  <div class="strong">{fmtNum(absence.hours)} ساعة غياب</div>
                {/if}
                <div class="small muted">
                  حد الحرمان: <span class="num">{fmtNum(absence.threshold)}%</span> لكل مقرر على حدة
                </div>
              </div>
            </div>
            <div class="progress">
              <div
                class="progress-bar is-{absence.level}"
                style="width: {Math.min(100, Math.max(0, absence.percent ?? 0))}%"
              ></div>
            </div>
            <div class="absence-hint small muted">
              {#if absence.deprived > 0}
                <Icon name="alert" size={15} />
                <span>
                  <strong class="abs-strong is-danger">{absence.deprived}</strong> مقرر متجاوز حد الحرمان — راجع شؤون الطلاب.
                </span>
              {:else if absence.near > 0}
                <Icon name="info" size={15} />
                <span>
                  <strong class="abs-strong is-warn">{absence.near}</strong> مقرر قريب من الحد — انتبه لغيابك.
                </span>
              {:else if absence.evaluated > 0}
                <Icon name="check" size={15} />
                <span>لا يوجد مقرر متجاوزاً حد الحرمان.</span>
              {:else}
                <Icon name="info" size={15} />
                <span>لا تتوفر إحصاءات غياب مقررة بعد.</span>
              {/if}
            </div>
            {#if absence.risky.length > 0}
              <div class="abs-risky">
                {#each absence.risky as c (c.key)}
                  <button
                    type="button"
                    class="abs-risky-row"
                    onclick={() => openCourse(c.key)}
                    title="عرض تفاصيل المقرر"
                  >
                    <span class="abs-risky-name">{c.name}</span>
                    <span class="abs-risky-val num">{fmtNum(c.worstPercent)}%</span>
                    <span
                      class={{
                        'abs-risky-tag': true,
                        'is-danger': c.level === 'deprived',
                        'is-warn': c.level === 'near',
                      }}
                    >
                      {ABSENCE_LEVEL_LABELS[c.level] ?? c.level}
                    </span>
                  </button>
                {/each}
              </div>
            {/if}
            <div class="absence-note tiny faint">
              النسبة العامة للغياب للمعلومة فقط؛ تقييم الحرمان يُحسب لكل مقرر ولكل نظري/عملي على حدة.
            </div>
          </div>
        {/if}
      </div>
    {/if}

    <section class="card ann-dash" aria-label="إعلانات الكلية">
      <div class="card-head">
        <div class="card-title"><Icon name="megaphone" size={18} /> إعلانات الكلية</div>
        <div class="ann-dash-actions">
          {#if app.announcementsSyncing}
            <span class="spinner spinner-sm"></span>
          {/if}
          <button type="button" class="btn btn-ghost btn-sm ann-all" onclick={() => app.go('announcements')}>
            كل الإعلانات <Icon name="arrow-right" size={15} />
          </button>
        </div>
      </div>
      {#if latestAnnouncements.length === 0}
        <div class="ann-dash-empty small muted">
          <Icon name="megaphone" size={16} />
          <span>
            {app.announcementsSyncing
              ? 'جارٍ جلب الإعلانات من موقع الكلية…'
              : 'لا توجد إعلانات محمّلة بعد. تُجلب الإعلانات من الموقع الرسمي للكلية.'}
          </span>
          {#if !app.announcementsSyncing}
            <button
              type="button"
              class="btn btn-outline btn-sm"
              onclick={() => app.syncAnnouncements(true)}
            >
              تحديث
            </button>
          {/if}
        </div>
      {:else}
        <div class="ann-dash-list">
          {#each latestAnnouncements as a (a.id)}
            <button type="button" class="ann-dash-item" onclick={() => app.focusAnnouncement(a.id)}>
              <span class="ann-dash-main">
                <span class="ann-dash-meta">
                  {#if a.category.trim()}
                    <span class="chip chip-accent ann-dash-cat">{a.category}</span>
                  {/if}
                  {#if formatAnnouncementDate(a.dateText, a.publishedAt)}
                    <span class="ann-dash-date">
                      <Icon name="calendar" size={12} />
                      {formatAnnouncementDate(a.dateText, a.publishedAt)}
                    </span>
                  {/if}
                </span>
                <span class="ann-dash-title">{fmtText(a.title)}</span>
                {#if a.excerpt.trim()}
                  <span class="ann-dash-excerpt">{a.excerpt}</span>
                {/if}
              </span>
              <span class="ann-dash-arrow"><Icon name="chevron-left" size={18} /></span>
            </button>
          {/each}
        </div>
      {/if}
    </section>

    <div class="dash-cols">
      {#if (data.personal?.length ?? 0) > 0 || profile.email || profile.phone}
        <div class="card">
          <div class="card-head">
            <div class="card-title"><Icon name="user" size={18} /> البيانات الشخصية</div>
          </div>
          <div class="kv-list">
            {#each data.personal ?? [] as p, i (p.label + i)}
              <div class="kv-row">
                <span class="kv-key">{p.label}</span>
                <span class="kv-val">{fmtText(p.value)}</span>
              </div>
            {/each}
            {#if !(data.personal ?? []).some((p) => p.label.includes('بريد')) && profile.email}
              <div class="kv-row">
                <span class="kv-key">البريد الإلكتروني</span>
                <span class="kv-val ltr">{profile.email}</span>
              </div>
            {/if}
            {#if !(data.personal ?? []).some((p) => p.label.includes('هاتف')) && profile.phone}
              <div class="kv-row">
                <span class="kv-key">الهاتف</span>
                <span class="kv-val ltr">{profile.phone}</span>
              </div>
            {/if}
          </div>
        </div>
      {/if}

      {#if panelItems.length > 0}
        <div class="panels-col">
          {#each panelItems as panel, i (panel.title + i)}
            <div class="card">
              {#if panel.title}
                <div class="card-head">
                  <div class="card-title"><Icon name="info" size={18} /> {panel.title}</div>
                </div>
              {/if}
              <div class="panel-text">
                {#each panel.lines as line, li (li)}
                  <p>{line}</p>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .hero {
    position: relative;
    display: flex;
    align-items: stretch;
    justify-content: space-between;
    gap: 20px;
    padding: 24px 26px;
    border-radius: 20px;
    overflow: hidden;
    color: var(--hero-text);
    background: var(--hero-bg);
    border: 1px solid var(--hero-border);
    box-shadow: var(--hero-shadow);
  }
  .hero::after {
    content: '';
    position: absolute;
    inset-inline-start: -60px;
    bottom: -110px;
    width: 260px;
    height: 260px;
    border-radius: 50%;
    border: 34px solid var(--hero-ring);
    pointer-events: none;
  }
  .hero-main {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 18px;
    min-width: 0;
  }
  .hero-photo {
    flex: none;
    width: 78px;
    height: 78px;
    border-radius: 22px;
    object-fit: cover;
    border: 2px solid var(--hero-chip-border);
    background: var(--bg-soft);
  }
  .hero-photo-fallback {
    display: grid;
    place-items: center;
    font-size: 24px;
    font-weight: 800;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
  }
  .hero-text {
    min-width: 0;
  }
  .hero-hi {
    font-size: 13px;
    font-weight: 600;
    color: var(--hero-accent);
  }
  .hero-name {
    font-size: 24px;
    font-weight: 800;
    line-height: 1.4;
    margin-top: 1px;
    overflow-wrap: anywhere;
    color: var(--hero-text);
  }
  .hero-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .hero-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--hero-chip-bg);
    border: 1px solid var(--hero-chip-border);
    color: var(--hero-chip-text);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.6;
  }
  .hero-side {
    position: relative;
    z-index: 1;
    flex: none;
    min-width: 168px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
    gap: 2px;
    padding: 14px 18px;
    border-radius: 16px;
    background: var(--hero-panel-bg);
    border: 1px solid var(--hero-panel-border);
  }
  .hero-side-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--hero-panel-label);
  }
  .hero-side-value {
    font-size: 38px;
    font-weight: 800;
    line-height: 1.25;
    color: var(--hero-accent);
  }
  .hero-side-term {
    font-size: 20px;
    line-height: 1.5;
  }
  .hero-side-foot {
    font-size: 11.5px;
    color: var(--hero-muted);
  }

  .dash-top {
    display: flex;
    align-items: flex-start;
    gap: 16px;
  }
  .metrics-area {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .sec-label {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text-muted);
  }
  .absence-card {
    flex: none;
    width: 290px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .absence-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .absence-value {
    font-size: 34px;
    font-weight: 800;
    line-height: 1.1;
    font-variant-numeric: tabular-nums;
  }
  .absence-meta {
    min-width: 0;
    line-height: 1.5;
  }
  .absence-hint {
    display: flex;
    align-items: center;
    gap: 6px;
    line-height: 1.6;
  }
  .absence-hint :global(.icon) {
    flex: none;
  }
  .abs-strong {
    font-weight: 800;
  }
  .abs-strong.is-danger {
    color: var(--danger);
  }
  .abs-strong.is-warn {
    color: var(--warn);
  }
  .abs-risky {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding-top: 2px;
  }
  .abs-risky-row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 8px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text);
    font-family: inherit;
    text-align: start;
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease;
  }
  .abs-risky-row:hover {
    border-color: var(--border-strong);
    background: var(--bg-hover);
  }
  .abs-risky-name {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .abs-risky-val {
    flex: none;
    font-size: 12px;
    font-weight: 700;
    color: var(--text);
  }
  .abs-risky-tag {
    flex: none;
    padding: 0 6px;
    border-radius: 999px;
    font-size: 10px;
    font-weight: 700;
    line-height: 1.8;
    background: var(--warn-soft);
    color: var(--warn);
  }
  .abs-risky-tag.is-danger {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .absence-note {
    line-height: 1.65;
  }

  .ann-dash {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .ann-dash-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ann-all {
    gap: 5px;
    color: var(--accent);
  }
  .ann-dash-empty {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    line-height: 1.7;
  }
  .ann-dash-empty :global(.icon) {
    color: var(--accent);
  }
  .ann-dash-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 10px;
  }
  .ann-dash-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 12px 14px;
    border-radius: 13px;
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text);
    font-family: inherit;
    text-align: start;
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease;
  }
  .ann-dash-item:hover {
    border-color: color-mix(in srgb, var(--accent) 40%, transparent);
    background: var(--bg-hover);
  }
  .ann-dash-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .ann-dash-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .ann-dash-cat {
    font-size: 10.5px;
  }
  .ann-dash-date {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--text-muted);
  }
  .ann-dash-title {
    font-size: 13.5px;
    font-weight: 700;
    line-height: 1.6;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .ann-dash-excerpt {
    font-size: 12px;
    line-height: 1.7;
    color: var(--text-muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .ann-dash-arrow {
    flex: none;
    display: inline-flex;
    color: var(--text-faint);
  }
  .ann-dash-item:hover .ann-dash-arrow {
    color: var(--accent);
  }

  .dash-cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 16px;
    align-items: start;
  }
  .panels-col {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .panel-text {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 14px;
    line-height: 1.9;
    color: var(--text-muted);
  }
  .panel-text p {
    margin: 0;
  }

  @media (max-width: 980px) {
    .dash-top {
      flex-direction: column;
    }
    .absence-card {
      width: 100%;
    }
  }
  @media (max-width: 760px) {
    .hero {
      flex-direction: column;
      padding: 20px;
    }
    .hero-side {
      align-items: flex-start;
      text-align: start;
    }
  }
  @media (max-width: 899px) {
    .hero {
      flex-direction: column;
      gap: 12px;
      padding: 16px;
      border-radius: 18px;
    }
    .hero::after {
      width: 180px;
      height: 180px;
      border-width: 24px;
      bottom: -90px;
    }
    .hero-main {
      gap: 12px;
    }
    .hero-photo {
      width: 58px;
      height: 58px;
      border-radius: 18px;
    }
    .hero-photo-fallback {
      font-size: 19px;
    }
    .hero-hi {
      font-size: 12.5px;
    }
    .hero-name {
      font-size: 20px;
      line-height: 1.35;
    }
    .hero-chips {
      gap: 5px;
      margin-top: 7px;
    }
    .hero-chip {
      font-size: 11.5px;
      padding: 2px 8px;
    }
    .hero-side {
      min-width: 0;
      width: 100%;
      flex-direction: row;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      gap: 4px 10px;
      text-align: start;
      padding: 9px 12px;
      border-radius: 12px;
    }
    .hero-side-label {
      font-size: 11.5px;
    }
    .hero-side-value {
      font-size: 22px;
    }
    .hero-side-term {
      font-size: 14px;
    }
    .hero-side-foot {
      font-size: 11px;
      flex-basis: 100%;
    }
    .dash-top {
      gap: 12px;
    }
    .grid-metrics {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 10px;
    }
    .stat-card {
      flex-direction: column;
      gap: 9px;
      padding: 12px;
      border-radius: 14px;
    }
    .stat-card .stat-icon {
      width: 34px;
      height: 34px;
      border-radius: 10px;
    }
    .stat-card .stat-icon :global(.icon) {
      width: 18px;
      height: 18px;
    }
    .stat-value {
      font-size: 20px;
    }
    .stat-label {
      font-size: 11.5px;
      line-height: 1.45;
    }
    .absence-card {
      width: 100%;
      gap: 9px;
      padding: 14px;
      border-radius: 14px;
    }
    .absence-value {
      font-size: 28px;
    }
    .absence-note {
      display: none;
    }
    .ann-dash {
      gap: 10px;
    }
    .ann-dash-list {
      grid-template-columns: 1fr;
      gap: 8px;
    }
    .ann-dash-item {
      padding: 11px 12px;
    }
    .ann-dash-title {
      font-size: 14px;
    }
    .dash-cols {
      grid-template-columns: 1fr;
      gap: 12px;
    }
    .panels-col {
      gap: 12px;
    }
    .panel-text {
      font-size: 14.5px;
    }
  }
</style>
