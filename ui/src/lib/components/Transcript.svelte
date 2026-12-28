<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { fmtNum, fmtText } from '../format';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  const data = $derived(app.cached?.transcript ?? null);
  const summary = $derived(data?.summary ?? null);

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب كشف الدرجات من المنظومة…'
      : app.sectionMessage(
          'transcript',
          'لم يُجلب كشف الدرجات بعد. اضغط تحديث لجلب البيانات من المنظومة.',
        ),
  );

  const finalGpaText = $derived.by(() => {
    const s = summary;
    if (!s) return '—';
    const t = (s.finalGpaText ?? '').trim();
    if (t.length > 0) return t;
    return s.finalGpa != null ? fmtNum(s.finalGpa) : '—';
  });

  const stats = $derived.by(() => {
    const s = summary;
    if (!s) return [];
    const out: { label: string; value: string; icon: string }[] = [];
    if (s.registeredCourses != null) {
      out.push({ label: 'مقررات مسجلة', value: fmtNum(s.registeredCourses), icon: 'book' });
    }
    if (s.completedCourses != null) {
      out.push({ label: 'مقررات مكتملة', value: fmtNum(s.completedCourses), icon: 'check' });
    }
    if (s.registeredUnits != null) {
      out.push({ label: 'وحدات مسجلة', value: fmtNum(s.registeredUnits), icon: 'folder' });
    }
    if (s.completedUnits != null) {
      out.push({ label: 'وحدات مكتملة', value: fmtNum(s.completedUnits), icon: 'award' });
    }
    return out;
  });
</script>

<div class="page">
  {#if !data || !summary}
    <div class="card">
      <EmptyState
        icon="award"
        tone={app.syncRunning ? 'accent' : 'warn'}
        title={app.syncRunning ? 'جارٍ جلب كشف الدرجات…' : 'لا يتوفر كشف الدرجات'}
        message={emptyMessage}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else}
    <section class="tr-head">
      <div class="tr-id">
        <div class="tr-kicker"><Icon name="cap" size={14} /> كشف الدرجات</div>
        <h2 class="tr-name">{fmtText(data.studentName, app.studentName || 'طالب')}</h2>
        <div class="tr-sub">
          {#if data.studentId}
            <span class="tr-chip"><Icon name="user" size={13} /> {data.studentId}</span>
          {/if}
          {#if data.major}
            <span class="tr-chip"><Icon name="book" size={13} /> {data.major}</span>
          {/if}
        </div>
      </div>
      <div class="tr-gpa">
        <div class="tr-gpa-label">المعدل التراكمي</div>
        <div class="tr-gpa-val num">{finalGpaText}</div>
      </div>
    </section>

    {#if stats.length > 0}
      <div class="grid-metrics">
        {#each stats as st (st.label)}
          <div class="card stat-card">
            <div class="stat-icon"><Icon name={st.icon} size={20} /></div>
            <div class="stat-body">
              <div class="stat-value">{st.value}</div>
              <div class="stat-label">{st.label}</div>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    {#if summary.pairs.length > 0}
      <div class="card tr-pairs">
        {#each summary.pairs as p, i (p.label + i)}
          <div class="pair">
            <span class="pair-label">{p.label}</span>
            <span class="pair-val">{fmtText(p.value)}</span>
          </div>
        {/each}
      </div>
    {/if}

    {#if data.terms.length === 0}
      <div class="card">
        <EmptyState
          compact
          icon="award"
          title="لا توجد فصول دراسية"
          message="لم تُسجل أي فصول أو مقررات في كشف الدرجات بعد."
        />
      </div>
    {:else}
      {#each data.terms as term, ti (term.name + ti)}
        <div class="card term-card">
          <div class="card-head">
            <div class="card-title"><Icon name="calendar" size={18} /> {fmtText(term.name, 'فصل دراسي')}</div>
            <span class="chip">{term.courses.length} مقررات</span>
          </div>

          {#if term.note}
            <div class="term-note">
              <Icon name="info" size={15} />
              <span>{term.note}</span>
            </div>
          {/if}

          {#if term.courses.length > 0}
            <div class="table-wrap">
              <table class="table">
                <thead>
                  <tr>
                    <th>#</th>
                    <th>الرمز</th>
                    <th>المقرر</th>
                    <th>الوحدات</th>
                    <th>التقدير</th>
                    <th>النقاط</th>
                  </tr>
                </thead>
                <tbody>
                  {#each term.courses as c (c.index + '-' + c.code)}
                    <tr>
                      <td class="cell-num muted">{c.index}</td>
                      <td class="cell-num ltr">{fmtText(c.code)}</td>
                      <td class="strong">{fmtText(c.name)}</td>
                      <td class="cell-num">{fmtText(c.unitsText || fmtNum(c.units))}</td>
                      <td><span class="chip grade-chip">{fmtText(c.grade)}</span></td>
                      <td class="cell-num">{fmtText(c.pointsText || fmtNum(c.points))}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {:else if !term.note}
            <p class="small muted">لا توجد مقررات مسجلة في هذا الفصل.</p>
          {/if}
        </div>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .tr-head {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 22px 26px;
    border-radius: 20px;
    overflow: hidden;
    color: #fff;
    background:
      radial-gradient(90% 150% at 100% 0%, rgba(251, 146, 60, 0.3), transparent 58%),
      linear-gradient(135deg, #262b33 0%, #1c1f25 60%, #23272e 100%);
    box-shadow: var(--shadow-md);
  }
  .tr-id {
    min-width: 0;
  }
  .tr-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    color: #fdba74;
  }
  .tr-name {
    margin-top: 4px;
    font-size: 23px;
    font-weight: 800;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }
  .tr-sub {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .tr-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 10px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.09);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: #e4e8ed;
    font-size: 12px;
    font-weight: 500;
    line-height: 1.6;
  }
  .tr-gpa {
    flex: none;
    min-width: 150px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 12px 20px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.09);
  }
  .tr-gpa-label {
    font-size: 12px;
    font-weight: 600;
    color: #cbd2da;
  }
  .tr-gpa-val {
    font-size: 34px;
    font-weight: 800;
    line-height: 1.25;
    color: #fdba74;
  }

  .tr-pairs {
    display: flex;
    flex-wrap: wrap;
    gap: 12px 34px;
    padding: 16px 20px;
  }
  .pair {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .pair-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .pair-val {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }

  .term-note {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 10px 12px;
    margin-bottom: 12px;
    border-radius: 10px;
    background: var(--info-soft);
    color: var(--info);
    font-size: 13px;
    line-height: 1.8;
  }
  .term-note :global(.icon) {
    flex: none;
    margin-top: 4px;
  }
  .grade-chip {
    min-width: 44px;
    justify-content: center;
  }

  @media (max-width: 760px) {
    .tr-head {
      flex-direction: column;
      align-items: flex-start;
    }
    .tr-gpa {
      align-items: flex-start;
    }
  }
</style>
