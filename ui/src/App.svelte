<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from './lib/stores/app.svelte';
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

  let contentEl = $state<HTMLElement | null>(null);

  onMount(() => {
    void app.init();
  });

  // Reset the scroll position whenever the visible screen changes.
  $effect(() => {
    const screen = app.screen;
    void screen;
    if (contentEl) contentEl.scrollTop = 0;
  });
</script>

{#if !app.booted}
  <div class="splash">
    <img class="splash-logo" src="/logo.png" alt="" />
    <div class="splash-title">تطبيق الطالب</div>
    <div class="splash-sub">كلية التقنية الصناعية — مصراتة</div>
    <div class="spinner spinner-lg splash-spin"></div>
    <p class="splash-note">جارٍ تجهيز التطبيق…</p>
  </div>
{:else if !app.hasAccount}
  <Login />
{:else}
  <div class="shell">
    <Sidebar />
    <div class="main">
      <Topbar />
      <main class={{ content: true, 'content-chat': app.screen === 'chat' }} bind:this={contentEl}>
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
        {:else if app.screen === 'chat'}
          <Assistant />
        {:else if app.screen === 'settings'}
          <Settings />
        {/if}
      </main>
    </div>
    <AssistantWidget />
  </div>
{/if}

<Toasts />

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
  }
  .content-chat {
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
</style>
