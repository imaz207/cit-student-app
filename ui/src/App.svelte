<script lang="ts">
  import { onMount } from 'svelte';
  import { app, type Screen } from './lib/stores/app.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Topbar from './lib/components/Topbar.svelte';
  import Toasts from './lib/components/Toasts.svelte';
  import Login from './lib/components/Login.svelte';
  import Dashboard from './lib/components/Dashboard.svelte';
  import Timetable from './lib/components/Timetable.svelte';
  import Exams from './lib/components/Exams.svelte';
  import Courses from './lib/components/Courses.svelte';
  import Transcript from './lib/components/Transcript.svelte';
  import Plan from './lib/components/Plan.svelte';
  import Contact from './lib/components/Contact.svelte';
  import ResultPage from './lib/components/Result.svelte';
  import Assistant from './lib/components/Assistant.svelte';
  import AssistantWidget from './lib/components/AssistantWidget.svelte';
  import Settings from './lib/components/Settings.svelte';
  import Announcements from './lib/components/Announcements.svelte';
  import LockScreen from './lib/components/LockScreen.svelte';
  import QuickSearch from './lib/components/QuickSearch.svelte';
  import CalendarDialog from './lib/components/CalendarDialog.svelte';
  import PrintDoc from './lib/components/PrintDoc.svelte';
  import PdfResultDialog from './lib/components/PdfResultDialog.svelte';
  import BottomNav from './lib/components/BottomNav.svelte';
  import MoreSheet from './lib/components/MoreSheet.svelte';

  // A hidden print window loads the app with `?print=<section>&token=...` and
  // renders only the print document (see src-tauri/src/pdf.rs).
  const query = typeof window !== 'undefined' ? new URLSearchParams(window.location.search) : null;
  const printSection = query?.get('print') ?? null;
  const printToken = query?.get('token') ?? '';
  const printMode = printSection !== null;

  let contentEl = $state<HTMLElement | null>(null);

  // Alt+1..9 jumps between the main screens; Ctrl+K opens quick search;
  // Esc closes the floating assistant or the quick search palette.
  const SHORTCUT_SCREENS: Screen[] = [
    'dashboard',
    'timetable',
    'exams',
    'courses',
    'transcript',
    'plan',
    'contact',
    'result',
    'announcements',
  ];

  function isTypingTarget(target: EventTarget | null): boolean {
    const el = target as HTMLElement | null;
    if (!el || typeof el.tagName !== 'string') return false;
    return (
      el.tagName === 'INPUT' ||
      el.tagName === 'TEXTAREA' ||
      el.tagName === 'SELECT' ||
      el.isContentEditable
    );
  }

  onMount(() => {
    if (printMode) return;
    void app.init();

    const onKeydown = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      // Ctrl+K (or Cmd+K) opens the quick search palette from anywhere.
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'k') {
        if (!app.hasAccount || app.locked) return;
        e.preventDefault();
        app.toggleQuickSearch();
        return;
      }
      if (e.ctrlKey || e.metaKey) return;
      if (e.key === 'Escape' && app.quickSearchOpen) {
        app.closeQuickSearch();
        return;
      }
      if (e.key === 'Escape' && app.chatOpen) {
        app.closeChat();
        return;
      }
      if (!e.altKey || e.shiftKey || !app.hasAccount || isTypingTarget(e.target)) return;
      const match = /^Digit([1-9])$/.exec(e.code);
      if (!match) return;
      const target = SHORTCUT_SCREENS[Number(match[1]) - 1];
      if (!target) return;
      e.preventDefault();
      app.go(target);
    };
    window.addEventListener('keydown', onKeydown);
    return () => window.removeEventListener('keydown', onKeydown);
  });

  // Reset the scroll position whenever the visible screen changes.
  $effect(() => {
    const screen = app.screen;
    void screen;
    if (contentEl) contentEl.scrollTop = 0;
  });
</script>

{#if printMode}
  <PrintDoc section={printSection!} token={printToken} />
{:else if app.printRequest}
  <div class="android-print-host">
    <PrintDoc
      section={app.printRequest.section}
      token={app.printRequest.token}
      themeOverride={app.theme}
      android={true}
      onDone={(res) => app.finishAndroidPdf(res)}
      onError={(msg) => app.failAndroidPdf(msg)}
    />
  </div>
{:else if !app.booted}
  <div class="splash">
    <img class="splash-logo" src="/logo.png" alt="" />
    <div class="splash-title">تطبيق الطالب</div>
    <div class="splash-sub">كلية التقنية الصناعية — مصراتة</div>
    <div class="spinner spinner-lg splash-spin"></div>
    <p class="splash-note">جارٍ تجهيز التطبيق…</p>
  </div>
{:else if app.locked}
  <LockScreen />
{:else if !app.hasAccount}
  <Login />
{:else}
  <div class={{ shell: true, 'is-mobile': app.isMobile }}>
    {#if !app.isMobile}
      <Sidebar />
    {/if}
    <div class="main">
      {#if !(app.isMobile && app.screen === 'chat')}
        <Topbar />
      {/if}
      <main
        class={{ content: true, 'content-chat': app.screen === 'chat', 'content-mobile': app.isMobile }}
        bind:this={contentEl}
      >
        {#key app.screen}
          <div class={{ 'screen-view': true, 'screen-view-chat': app.screen === 'chat' }}>
            {#if app.screen === 'dashboard'}
              <Dashboard />
            {:else if app.screen === 'timetable'}
              <Timetable />
            {:else if app.screen === 'exams'}
              <Exams />
            {:else if app.screen === 'courses'}
              <Courses />
            {:else if app.screen === 'transcript'}
              <Transcript />
            {:else if app.screen === 'plan'}
              <Plan />
            {:else if app.screen === 'contact'}
              <Contact />
            {:else if app.screen === 'result'}
              <ResultPage />
            {:else if app.screen === 'announcements'}
              <Announcements />
            {:else if app.screen === 'chat'}
              <Assistant />
            {:else if app.screen === 'settings'}
              <Settings />
            {/if}
          </div>
        {/key}
      </main>
    </div>
    <AssistantWidget />
    {#if app.isMobile && app.screen !== 'chat'}
      <BottomNav />
    {/if}
    <MoreSheet />
    <PdfResultDialog />
    <CalendarDialog />
    <QuickSearch />
  </div>
{/if}

{#if !printMode}
  <Toasts />
{/if}

<style>
  .splash {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background:
      radial-gradient(60% 55% at 50% 30%, var(--login-glow-1), transparent 70%),
      var(--bg);
    color: var(--text);
  }
  .splash-logo {
    width: 84px;
    height: 84px;
    border-radius: 24px;
    margin-bottom: 10px;
    box-shadow: 0 20px 50px -18px rgba(251, 146, 60, 0.7);
  }
  .splash-title {
    font-size: 24px;
    font-weight: 800;
    color: var(--text);
  }
  .splash-sub {
    font-size: 13px;
    color: var(--text-muted);
  }
  .splash-spin {
    margin-top: 22px;
    color: var(--accent);
  }
  .splash-note {
    font-size: 12.5px;
    color: var(--text-muted);
    margin-top: 4px;
  }

  .shell {
    display: flex;
    height: 100%;
    overflow: hidden;
  }
  .main {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    -webkit-overflow-scrolling: touch;
  }
  .content-mobile {
    padding-bottom: calc(66px + env(safe-area-inset-bottom, 0px));
  }
  .content-mobile.content-chat {
    padding-bottom: 0;
  }
  .content-chat {
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .screen-view {
    min-height: 100%;
    animation: view-in 0.24s cubic-bezier(0.2, 0.75, 0.2, 1) backwards;
  }
  .screen-view-chat {
    flex: 1;
    min-height: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .screen-view-chat > :global(*) {
    flex: 1;
    min-height: 0;
  }
  .android-print-host {
    position: relative;
    min-height: 100%;
    background: #ffffff;
  }
  @keyframes view-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
</style>
