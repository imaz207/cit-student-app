<script lang="ts">
  import { app, type Screen } from '../stores/app.svelte';
  import { assistant } from '../stores/assistant.svelte';
  import { initials } from '../format';
  import type { SectionKey } from '../types';
  import Icon from './Icon.svelte';

  interface NavItem {
    screen: Screen;
    label: string;
    icon: string;
    section?: SectionKey;
  }

  const items: NavItem[] = [
    { screen: 'dashboard', label: 'الرئيسية', icon: 'home', section: 'dashboard' },
    { screen: 'timetable', label: 'جدول المحاضرات', icon: 'calendar', section: 'timetable' },
    { screen: 'exams', label: 'الامتحانات', icon: 'exam', section: 'exams' },
    { screen: 'courses', label: 'المقررات', icon: 'book', section: 'courses' },
    { screen: 'transcript', label: 'كشف الدرجات', icon: 'award', section: 'transcript' },
    { screen: 'plan', label: 'الخطة الدراسية', icon: 'map', section: 'plan' },
    { screen: 'contact', label: 'التواصل', icon: 'message', section: 'contact' },
    { screen: 'result', label: 'النتيجة', icon: 'shield', section: 'result' },
  ];

  function dotClass(section: SectionKey | undefined): string {
    if (!section) return '';
    const st = app.sectionStatus(section);
    if (st.kind === 'running') return 'dot-run';
    if (st.kind === 'failed') return 'dot-danger';
    if (st.kind === 'blocked') return 'dot-warn';
    if (st.kind === 'unavailable') return 'dot-muted';
    return '';
  }

  function dotTitle(section: SectionKey | undefined): string {
    if (!section) return '';
    const st = app.sectionStatus(section);
    if (st.kind === 'failed') return st.message ?? 'تعذّر جلب هذا القسم';
    if (st.kind === 'blocked') return st.message ?? 'هذا القسم محجوب';
    if (st.kind === 'unavailable') return st.message ?? 'هذا القسم غير متاح';
    return '';
  }

  let studentMeta = $derived(
    [
      app.cached?.dashboard?.profile.department || app.account?.department || '',
      app.term,
    ]
      .filter((v) => v.trim().length > 0)
      .join(' • '),
  );
</script>

<aside class="sidebar">
  <div class="brand">
    <img class="brand-logo" src="/logo.png" alt="" />
    <div class="brand-text">
      <div class="brand-name">تطبيق الطالب</div>
      <div class="brand-sub">كلية التقنية الصناعية — مصراتة</div>
    </div>
  </div>

  <button
    type="button"
    class="student"
    onclick={() => app.go('settings')}
    title="الحساب والإعدادات"
  >
    {#if app.cached?.photoDataUrl}
      <img class="avatar" src={app.cached.photoDataUrl} alt="" />
    {:else}
      <span class="avatar avatar-fallback">{initials(app.studentName || 'طالب')}</span>
    {/if}
    <span class="student-text">
      <span class="student-name">{app.studentName || 'طالب'}</span>
      <span class="student-meta">{studentMeta || app.account?.studentId || ''}</span>
    </span>
  </button>

  <nav class="nav" aria-label="القائمة الرئيسية">
    <div class="nav-label">القائمة</div>
    {#each items as item (item.screen)}
      {let dot = $derived(dotClass(item.section))}
      <button
        type="button"
        class={{ 'nav-item': true, active: app.screen === item.screen }}
        aria-current={app.screen === item.screen ? 'page' : undefined}
        onclick={() => app.go(item.screen)}
        title={item.label}
      >
        <Icon name={item.icon} size={19} />
        <span class="nav-text">{item.label}</span>
        {#if dot}
          <span class="nav-dot {dot}" title={dotTitle(item.section)}></span>
        {/if}
      </button>
    {/each}

    <div class="nav-label">المساعد</div>
    <button
      type="button"
      class={{ 'nav-item': true, 'nav-ai': true, active: app.screen === 'chat' }}
      aria-current={app.screen === 'chat' ? 'page' : undefined}
      onclick={() => app.go('chat')}
      title="المساعد الذكي"
    >
      <Icon name="sparkles" size={19} />
      <span class="nav-text">المساعد الذكي</span>
      {#if assistant.streaming}
        <span class="nav-dot dot-run" title="جارٍ توليد الرد"></span>
      {/if}
    </button>
  </nav>

  <div class="side-foot">
    <button
      type="button"
      class={{ 'foot-btn': true, active: app.screen === 'settings' }}
      onclick={() => app.go('settings')}
      title="الإعدادات"
    >
      <Icon name="settings" size={19} />
      <span>الإعدادات</span>
    </button>
    <button
      type="button"
      class="foot-btn foot-icon"
      onclick={() => app.toggleTheme()}
      title={app.theme === 'dark' ? 'المظهر الفاتح' : 'المظهر الداكن'}
      aria-label="تبديل المظهر"
    >
      <Icon name={app.theme === 'dark' ? 'sun' : 'moon'} size={19} />
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: 234px;
    flex: none;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px 12px 12px;
    background:
      radial-gradient(120% 60% at 50% 0%, rgba(251, 146, 60, 0.16), transparent 60%),
      var(--side-bg);
    color: var(--side-text);
    border-inline-end: 1px solid rgba(0, 0, 0, 0.25);
    overflow: hidden;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 6px;
    min-width: 0;
  }
  .brand-logo {
    width: 38px;
    height: 38px;
    border-radius: 11px;
    flex: none;
    box-shadow: 0 6px 16px -8px rgba(251, 146, 60, 0.8);
  }
  .brand-text {
    min-width: 0;
    line-height: 1.35;
  }
  .brand-name {
    font-size: 16px;
    font-weight: 800;
    color: #fff;
    letter-spacing: 0;
  }
  .brand-sub {
    font-size: 10.5px;
    color: var(--side-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .student {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px 10px;
    text-align: start;
    background: var(--side-bg-soft);
    border: 1px solid var(--side-border);
    border-radius: 13px;
    color: inherit;
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease;
  }
  .student:hover {
    border-color: rgba(251, 146, 60, 0.45);
    background: #2f353e;
  }
  .avatar {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    object-fit: cover;
    flex: none;
    background: var(--side-bg);
  }
  .avatar-fallback {
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
    font-weight: 700;
    font-size: 13.5px;
  }
  .student-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.45;
  }
  .student-name {
    font-size: 13px;
    font-weight: 700;
    color: #fff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .student-meta {
    font-size: 11px;
    color: var(--side-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .nav {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-bottom: 4px;
  }
  .nav-label {
    padding: 9px 10px 4px;
    font-size: 10.5px;
    font-weight: 700;
    color: rgba(154, 163, 174, 0.85);
    letter-spacing: 0.02em;
  }
  .nav-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 38px;
    padding: 0 11px;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: #c9d0d8;
    font-size: 13.5px;
    font-weight: 500;
    text-align: start;
    transition:
      background-color 0.15s ease,
      color 0.15s ease;
  }
  .nav-item:hover {
    background: var(--side-hover);
    color: #fff;
  }
  .nav-item.active {
    background: rgba(251, 146, 60, 0.15);
    color: #fff;
    font-weight: 700;
  }
  .nav-item.active::before {
    content: '';
    position: absolute;
    inset-inline-start: 0;
    top: 9px;
    bottom: 9px;
    width: 3px;
    border-radius: 3px;
    background: #fb923c;
  }
  .nav-item.active :global(.icon) {
    color: #fb923c;
  }
  .nav-text {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nav-ai {
    margin-top: 2px;
    background: linear-gradient(90deg, rgba(251, 146, 60, 0.16), rgba(251, 146, 60, 0.05));
    border: 1px solid rgba(251, 146, 60, 0.24);
    color: #ffe1cb;
    font-weight: 700;
  }
  .nav-ai:hover {
    background: rgba(251, 146, 60, 0.2);
    color: #fff;
  }
  .nav-ai.active {
    background: linear-gradient(90deg, rgba(251, 146, 60, 0.32), rgba(251, 146, 60, 0.12));
    border-color: rgba(251, 146, 60, 0.5);
  }
  .nav-ai :global(.icon) {
    color: #fb923c;
  }
  .nav-dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    margin-inline-start: auto;
  }
  .dot-run {
    background: #fb923c;
    animation: blink 1s ease-in-out infinite;
  }
  .dot-danger {
    background: #f87171;
  }
  .dot-warn {
    background: #fbbf24;
  }
  .dot-muted {
    background: #6b7280;
  }

  .side-foot {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding-top: 10px;
    border-top: 1px solid var(--side-border);
  }
  .foot-btn {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 10px;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: var(--side-muted);
    font-size: 13px;
    font-weight: 600;
    transition:
      background-color 0.15s ease,
      color 0.15s ease;
  }
  .foot-btn:hover {
    background: var(--side-hover);
    color: #fff;
  }
  .foot-btn.active {
    color: #fff;
    background: var(--side-hover);
  }
  .foot-icon {
    flex: none;
    width: 38px;
    padding: 0;
    justify-content: center;
  }

  @media (max-width: 1080px) {
    .sidebar {
      width: 68px;
      padding: 16px 9px 12px;
      align-items: center;
      gap: 10px;
    }
    .brand {
      padding: 0;
      justify-content: center;
    }
    .brand-text,
    .student-text,
    .nav-text,
    .nav-label,
    .foot-btn span {
      display: none;
    }
    .student {
      width: 44px;
      padding: 3px;
      justify-content: center;
      background: transparent;
      border-color: transparent;
    }
    .student:hover {
      background: var(--side-bg-soft);
    }
    .nav {
      width: 100%;
      align-items: center;
    }
    .nav-item {
      width: 42px;
      padding: 0;
      justify-content: center;
    }
    .nav-item.active::before {
      display: none;
    }
    .nav-dot {
      position: absolute;
      top: 6px;
      inset-inline-end: 6px;
      margin: 0;
      width: 6px;
      height: 6px;
    }
    .nav-ai {
      margin-top: 8px;
    }
    .side-foot {
      flex-direction: column;
      width: 100%;
      gap: 4px;
    }
    .foot-btn {
      flex: none;
      width: 42px;
      padding: 0;
      justify-content: center;
    }
  }
</style>
