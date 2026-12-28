<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { fmtNum, fmtText, formatPanelLines, initials } from '../format';
  import type { Dashboard as DashboardModel, DashboardMetrics, Metric } from '../types';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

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
    const t = data?.metricsTyped;
    if (!t || t.absencePercent == null) return null;
    const p = t.absencePercent;
    const level = p >= 25 ? 'danger' : p >= 15 ? 'warn' : 'success';
    return { percent: p, hours: t.absenceHours, level };
  });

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
            <div class="sec-label">مؤشر الغياب</div>
            <div class="absence-head">
              <div class="absence-value" style="color: var(--{absence.level})">
                {fmtNum(absence.percent)}%
              </div>
              <div class="absence-meta">
                {#if absence.hours != null}
                  <div class="strong">{fmtNum(absence.hours)} ساعة غياب</div>
                {/if}
                <div class="small muted">نسبة الغياب من إجمالي المحاضرات المسجلة</div>
              </div>
            </div>
            <div class="progress">
              <div
                class="progress-bar is-{absence.level}"
                style="width: {Math.min(100, Math.max(0, absence.percent))}%"
              ></div>
            </div>
            <div class="absence-hint small muted">
              {#if absence.percent >= 25}
                <Icon name="alert" size={15} />
                النسبة مرتفعة — راجع شؤون الطلاب قبل تجاوز الحد المسموح.
              {:else if absence.percent >= 15}
                <Icon name="info" size={15} />
                انتبه لنسبة الغياب حتى لا تتجاوز الحد المسموح.
              {:else}
                <Icon name="check" size={15} />
                نسبة الغياب ضمن الحدود الآمنة.
              {/if}
            </div>
          </div>
        {/if}
      </div>
    {/if}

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
</style>
