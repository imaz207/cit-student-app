<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { toApiError } from '../api';
  import { app } from '../stores/app.svelte';
  import { assistant } from '../stores/assistant.svelte';
  import { formatRelativeShort, modelDisplayName, TOOL_LABELS } from '../format';
  import { renderMarkdown } from '../markdown';
  import type { Conversation } from '../types';
  import Icon from './Icon.svelte';

  /** `compact` renders the small floating dock version (no side panel). */
  let { compact = false }: { compact?: boolean } = $props();

  const suggestions = [
    'ما هو جدول محاضراتي اليوم؟',
    'متى امتحاناتي القادمة؟ وكم بقي عليها؟',
    'لخّص حالتي في الحضور والغياب.',
    'ما هي المقررات المسجلة هذا الفصل؟',
    'كم وحدة أنجزت وما هو معدلي التراكمي؟',
    'افتح لي صفحة المقررات',
  ];

  let input = $state('');
  let textarea = $state<HTMLTextAreaElement | null>(null);
  let scroller = $state<HTMLDivElement | null>(null);
  let stick = true;

  let editingId = $state<string | null>(null);
  let editTitle = $state('');
  let confirmId = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let showHistory = $state(false);
  let showMobileDrawer = $state(false);

  onMount(() => {
    const onBack = (e: Event): void => {
      if (compact || !app.isMobile || app.screen !== 'chat') return;
      if (showMobileDrawer) {
        e.preventDefault();
        showMobileDrawer = false;
      } else {
        e.preventDefault();
        app.collapseChat();
      }
    };
    window.addEventListener('cit-back', onBack);
    return () => window.removeEventListener('cit-back', onBack);
  });

  const ready = $derived(assistant.configured);
  const convs = $derived(
    [...assistant.conversations].sort((a, b) => b.updatedAt - a.updatedAt),
  );
  const title = $derived(assistant.currentConversation?.title ?? 'محادثة جديدة');
  const shownSuggestions = $derived(compact ? suggestions.slice(0, 4) : suggestions);
  const modelLabel = $derived(
    assistant.settings.model ? modelDisplayName(assistant.settings.model) : '',
  );

  // A scalar that changes whenever the timeline content changes (including
  // streamed characters) so the auto-scroll effect can react to it.
  const scrollSignal = $derived.by(() => {
    const parts: string[] = [String(assistant.timeline.length)];
    for (const it of assistant.timeline) {
      if (it.kind === 'assistant') {
        parts.push(`${it.content.length}:${it.streaming ? 1 : 0}:${it.cancelled ? 1 : 0}`);
      } else if (it.kind === 'tool') {
        parts.push(`${it.status}:${it.summary.length}`);
      }
    }
    return parts.join('|');
  });

  let lastConv: string | null | undefined = undefined;

  $effect(() => {
    const id = assistant.currentId;
    if (id !== lastConv) {
      lastConv = id;
      stick = true;
      void tick().then(() => {
        if (scroller) scroller.scrollTop = scroller.scrollHeight;
      });
    }
  });

  $effect(() => {
    void scrollSignal;
    if (stick) {
      void tick().then(() => {
        if (scroller) scroller.scrollTop = scroller.scrollHeight;
      });
    }
  });

  function scrollToBottom(force = false): void {
    if (force) stick = true;
    void tick().then(() => {
      if (scroller) scroller.scrollTop = scroller.scrollHeight;
    });
  }

  function onScroll(): void {
    const el = scroller;
    if (!el) return;
    const dist = el.scrollHeight - el.scrollTop - el.clientHeight;
    stick = dist < 90;
  }

  function resizeInput(): void {
    const el = textarea;
    if (!el) return;
    el.style.height = 'auto';
    const max = 168;
    const next = Math.min(el.scrollHeight, max);
    el.style.height = `${next}px`;
    el.style.overflowY = el.scrollHeight > max ? 'auto' : 'hidden';
  }

  async function send(raw?: string): Promise<void> {
    const content = (raw ?? input).trim();
    if (!content || assistant.streaming || !assistant.configured) return;
    if (raw === undefined) {
      input = '';
      void tick().then(resizeInput);
    }
    actionError = null;
    stick = true;
    await assistant.send(content, app.screenContext());
    textarea?.focus();
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }

  function newChat(): void {
    if (assistant.streaming) return;
    assistant.newConversation();
    actionError = null;
    editingId = null;
    confirmId = null;
    showHistory = false;
    showMobileDrawer = false;
    scrollToBottom(true);
    textarea?.focus();
  }

  function openConv(id: string): void {
    if (assistant.streaming || assistant.loadingMessages) return;
    if (id === assistant.currentId) {
      showHistory = false;
      showMobileDrawer = false;
      return;
    }
    editingId = null;
    confirmId = null;
    actionError = null;
    showHistory = false;
    showMobileDrawer = false;
    void assistant.openConversation(id);
  }

  function toggleHistory(): void {
    showHistory = !showHistory;
    confirmId = null;
  }

  function onWindowClick(e: MouseEvent): void {
    if (!showHistory) return;
    const el = e.target as HTMLElement | null;
    if (!el || !el.closest('.history-pop') && !el.closest('.history-btn')) {
      showHistory = false;
    }
  }

  function onWindowKeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape') return;
    if (showHistory) {
      showHistory = false;
    } else if (showMobileDrawer) {
      showMobileDrawer = false;
    } else if (compact && app.chatOpen) {
      app.closeChat();
    }
  }

  function focusSelect(node: HTMLInputElement): void {
    queueMicrotask(() => {
      node.focus();
      node.select();
    });
  }

  function startRename(c: Conversation): void {
    editingId = c.id;
    editTitle = c.title;
    confirmId = null;
  }

  async function commitRename(c: Conversation): Promise<void> {
    if (editingId !== c.id) return;
    editingId = null;
    const next = editTitle.trim();
    if (!next || next === c.title) return;
    try {
      await assistant.renameConversation(c.id, next);
    } catch (e) {
      actionError = toApiError(e).message;
    }
  }

  function cancelRename(): void {
    editingId = null;
  }

  function onRenameKey(e: KeyboardEvent, c: Conversation): void {
    if (e.key === 'Enter') {
      e.preventDefault();
      void commitRename(c);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      cancelRename();
    }
  }

  async function removeConv(c: Conversation): Promise<void> {
    confirmId = null;
    actionError = null;
    try {
      await assistant.deleteConversation(c.id);
    } catch (e) {
      actionError = toApiError(e).message;
    }
  }

  function openSettings(): void {
    if (compact) app.closeChat();
    app.go('settings');
  }
</script>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKeydown} />

<div class={{ assistant: true, 'is-compact': compact }}>
  {#if !compact && app.isMobile && showMobileDrawer}
    <button
      type="button"
      class="drawer-backdrop"
      onclick={() => (showMobileDrawer = false)}
      aria-label="إغلاق المحادثات"
      tabindex="-1"
    ></button>
  {/if}
  {#if !compact}
  <aside class={{ 'conv-panel': true, 'mobile-open': showMobileDrawer }} aria-label="المحادثات">
    <div class="cp-head">
      <div class="cp-title"><Icon name="folder" size={16} /> المحادثات</div>
      <button
        type="button"
        class="btn btn-soft btn-sm"
        onclick={newChat}
        disabled={assistant.streaming}
        title="بدء محادثة جديدة"
      >
        <Icon name="plus" size={15} /> جديدة
      </button>
    </div>

    <div class="conv-list">
      {#if convs.length === 0}
        <div class="conv-empty small">
          لا توجد محادثات بعد.
          <br />
          ابدأ بسؤال المساعد عن بياناتك.
        </div>
      {/if}

      {#each convs as c (c.id)}
        {let active = $derived(assistant.currentId === c.id)}
        <div class={{ 'conv-item': true, active }}>
          {#if editingId === c.id}
            <input
              class="input input-sm rename-input"
              bind:value={editTitle}
              {@attach focusSelect}
              onkeydown={(e) => onRenameKey(e, c)}
              onblur={() => commitRename(c)}
              aria-label="اسم المحادثة"
              maxlength="120"
            />
          {:else}
            <button
              type="button"
              class="conv-main"
              onclick={() => openConv(c.id)}
              title={c.title}
              disabled={assistant.streaming && !active}
            >
              <span class="conv-title">{c.title || 'محادثة'}</span>
              <span class="conv-time">{formatRelativeShort(c.updatedAt)}</span>
            </button>

            {#if confirmId === c.id}
              <div class="conv-confirm">
                <button type="button" class="btn btn-danger btn-sm" onclick={() => removeConv(c)}>
                  حذف
                </button>
                <button
                  type="button"
                  class="icon-btn"
                  onclick={() => (confirmId = null)}
                  title="إلغاء"
                  aria-label="إلغاء الحذف"
                >
                  <Icon name="x" size={14} />
                </button>
              </div>
            {:else}
              <div class="conv-actions">
                <button
                  type="button"
                  class="icon-btn"
                  onclick={() => startRename(c)}
                  title="إعادة تسمية"
                  aria-label="إعادة تسمية المحادثة"
                >
                  <Icon name="edit" size={14} />
                </button>
                <button
                  type="button"
                  class="icon-btn danger"
                  onclick={() => (confirmId = c.id)}
                  title="حذف المحادثة"
                  aria-label="حذف المحادثة"
                  disabled={assistant.streaming && active}
                >
                  <Icon name="trash" size={14} />
                </button>
              </div>
            {/if}
          {/if}
        </div>
      {/each}
    </div>
  </aside>
  {/if}

  <section class="chat" aria-label="محادثة المساعد">
    <header class="chat-head">
      <div class="chat-title-wrap">
        {#if compact}
          <button
            type="button"
            class={{ 'icon-btn': true, 'history-btn': true, active: showHistory }}
            onclick={toggleHistory}
            title="المحادثات"
            aria-label="المحادثات"
            aria-expanded={showHistory}
          >
            <Icon name="history" size={18} />
          </button>
        {:else if app.isMobile}
          <button
            type="button"
            class={{ 'icon-btn': true, 'mobile-drawer-btn': true, active: showMobileDrawer }}
            onclick={() => (showMobileDrawer = !showMobileDrawer)}
            title="المحادثات"
            aria-label="المحادثات"
            aria-expanded={showMobileDrawer}
          >
            <Icon name="history" size={19} />
          </button>
        {/if}
        <div class="chat-title">{title}</div>
        {#if assistant.settings.model}
          <span class="chip chat-model" title={assistant.settings.model}>{modelLabel}</span>
        {/if}
      </div>
      <div class="head-actions">
        <button
          type="button"
          class="icon-btn"
          onclick={newChat}
          disabled={assistant.streaming}
          title="محادثة جديدة"
          aria-label="محادثة جديدة"
        >
          <Icon name="plus" size={17} />
        </button>
        {#if compact}
          <button
            type="button"
            class="icon-btn"
            onclick={() => app.expandChat()}
            title="فتح في نافذة كاملة"
            aria-label="تكبير"
          >
            <Icon name="expand" size={16} />
          </button>
          <button
            type="button"
            class="icon-btn"
            onclick={() => app.closeChat()}
            title="إغلاق"
            aria-label="إغلاق"
          >
            <Icon name="x" size={17} />
          </button>
        {:else}
          <button
            type="button"
            class={app.isMobile ? 'icon-btn mobile-back-btn' : 'btn btn-ghost btn-sm'}
            onclick={() => app.collapseChat()}
            title={app.isMobile ? 'رجوع' : 'تصغير إلى النافذة العائمة'}
            aria-label={app.isMobile ? 'رجوع' : undefined}
          >
            {#if app.isMobile}
              <Icon name="arrow-right" size={19} />
            {:else}
              <Icon name="chevron-down" size={16} /> تصغير
            {/if}
          </button>
        {/if}
      </div>
    </header>

    {#if compact && showHistory}
      <div class="history-pop" role="dialog" aria-label="المحادثات">
        <div class="history-head">
          <span class="history-title"><Icon name="history" size={15} /> المحادثات</span>
          <button
            type="button"
            class="btn btn-soft btn-sm"
            onclick={newChat}
            disabled={assistant.streaming}
          >
            <Icon name="plus" size={14} /> جديدة
          </button>
        </div>
        <div class="history-list">
          {#if convs.length === 0}
            <div class="conv-empty small">
              لا توجد محادثات بعد.<br />ابدأ بسؤال المساعد عن بياناتك.
            </div>
          {/if}
          {#each convs as c (c.id)}
            {let active = $derived(assistant.currentId === c.id)}
            <div class={{ 'conv-item': true, active }}>
              <button
                type="button"
                class="conv-main"
                onclick={() => openConv(c.id)}
                title={c.title}
                disabled={assistant.streaming && !active}
              >
                <span class="conv-title">{c.title || 'محادثة'}</span>
                <span class="conv-time">{formatRelativeShort(c.updatedAt)}</span>
              </button>
              {#if confirmId === c.id}
                <div class="conv-confirm">
                  <button type="button" class="btn btn-danger btn-sm" onclick={() => removeConv(c)}>
                    حذف
                  </button>
                  <button
                    type="button"
                    class="icon-btn"
                    onclick={() => (confirmId = null)}
                    title="إلغاء"
                    aria-label="إلغاء الحذف"
                  >
                    <Icon name="x" size={14} />
                  </button>
                </div>
              {:else}
                <div class="conv-actions">
                  <button
                    type="button"
                    class="icon-btn danger"
                    onclick={() => (confirmId = c.id)}
                    title="حذف المحادثة"
                    aria-label="حذف المحادثة"
                    disabled={assistant.streaming && active}
                  >
                    <Icon name="trash" size={14} />
                  </button>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {/if}

    <div class="thread" bind:this={scroller} onscroll={onScroll}>
      {#if !assistant.settingsLoaded && !assistant.loaded}
        <div class="center-load"><span class="spinner"></span></div>
      {:else if assistant.timeline.length === 0}
        {#if !ready}
          <div class="setup-wrap">
            <div class="setup-card">
              <div class="setup-icon"><Icon name="sparkles" size={30} /></div>
              <h2>فعّل المساعد الذكي</h2>
              <p class="muted">
                المساعد يقرأ بياناتك الدراسية من التطبيق ويجيبك عنها بالعربية، ويمكنه فتح الشاشات
                وتحديث البيانات. أنت تستخدم مفتاحك الخاص.
              </p>
              <ol class="setup-steps">
                <li>
                  <span>1</span>
                  <div>
                    <strong>اختر المزوّد</strong> وأدخل مفتاح API الخاص بك — العنوان والموديل
                    جاهزان لأشهر المزوّدين.
                  </div>
                </li>
                <li>
                  <span>2</span>
                  <div>
                    <strong>اضغط «حفظ المفتاح» ثم «حفظ الإعدادات»</strong> — يُحفظ المفتاح مشفّراً في
                    {app.isAndroid ? 'Android Keystore' : 'Windows Credential Manager'} ولا يُرسل إلا
                    إلى مزوّدك. اختبار الاتصال وجلب الموديلات لا يحفظان المفتاح تلقائياً.
                  </div>
                </li>
                <li>
                  <span>3</span>
                  <div><strong>عُد إلى هنا وابدأ السؤال</strong> عن جدولك وامتحاناتك ومقرراتك.</div>
                </li>
              </ol>
              <button type="button" class="btn btn-primary" onclick={openSettings}>
                <Icon name="settings" size={17} /> فتح إعدادات المساعد
              </button>
            </div>
          </div>
        {:else}
          <div class="welcome">
            <div class="welcome-icon"><Icon name="sparkles" size={30} /></div>
            <h2>كيف أساعدك اليوم؟</h2>
            <p class="muted">
              اسألني عن جدولك، امتحاناتك، مقرراتك، حضورك، أو درجاتك — ويمكنني أيضاً فتح الشاشات
              وتحديث البيانات من المنظومة.
            </p>
            <div class="suggestion-grid">
              {#each shownSuggestions as s (s)}
                <button type="button" class="suggestion" onclick={() => send(s)}>
                  <span>{s}</span>
                  <Icon name="arrow-right" size={15} />
                </button>
              {/each}
            </div>
          </div>
        {/if}
      {:else}
        <div class="thread-inner">
          {#each assistant.timeline as item (item.id)}
            {#if item.kind === 'user'}
              <div class="msg-row user-row">
                <div class={{ 'user-bubble': true, 'is-pending': item.pending }}>{item.content}</div>
              </div>
            {:else if item.kind === 'assistant'}
              <div class="msg-row assistant-row">
                <div class="avatar-ai"><Icon name="sparkles" size={16} /></div>
                <div class="assistant-body">
                  <div class={{ 'assistant-bubble': true, 'is-streaming': item.streaming }}>
                    {#if item.content}
                      <div class="md">{@html renderMarkdown(item.content)}</div>
                    {:else if item.streaming}
                      <div class="typing" aria-label="جارٍ توليد الرد">
                        <span></span><span></span><span></span>
                      </div>
                    {/if}
                    {#if item.streaming && item.content}
                      <span class="caret"></span>
                    {/if}
                  </div>
                  {#if item.cancelled || item.fallback}
                    <div class="msg-tags">
                      {#if item.cancelled}
                        <span class="chip"><Icon name="stop" size={11} /> تم إيقاف التوليد</span>
                      {/if}
                      {#if item.fallback}
                        <span class="chip chip-warn" title="لم يستخدم المساعد الأدوات في هذا الرد">
                          وضع السياق المختصر
                        </span>
                      {/if}
                    </div>
                  {/if}
                </div>
              </div>
            {:else if item.kind === 'tool'}
              <div class="msg-row tool-row">
                <div
                  class={{ 'tool-card': true, 'is-running': item.status === 'running', 'is-done': item.status === 'done', 'is-error': item.status === 'error' }}
                >
                  <div class="tool-ic">
                    {#if item.status === 'running'}
                      <span class="spinner spinner-sm"></span>
                    {:else if item.status === 'done'}
                      <Icon name="check" size={15} />
                    {:else}
                      <Icon name="x" size={15} />
                    {/if}
                  </div>
                  <div class="tool-body">
                    <div class="tool-top">
                      <span class="tool-label">
                        {item.label || TOOL_LABELS[item.name] || item.name}
                      </span>
                      <span class="tool-name ltr">{item.name}</span>
                    </div>
                    {#if item.summary}
                      <div class="tool-summary">{item.summary}</div>
                    {/if}
                  </div>
                </div>
              </div>
            {:else if item.kind === 'error'}
              <div class="msg-row error-row">
                <div class="error-card" role="alert">
                  <Icon name="alert" size={18} />
                  <div>
                    <div class="error-msg">{item.message}</div>
                    {#if item.code}
                      <div class="error-code ltr">{item.code}</div>
                    {/if}
                  </div>
                </div>
              </div>
            {/if}
          {/each}
        </div>
      {/if}
    </div>

    {#if actionError}
      <div class="action-error" role="alert">
        <Icon name="alert" size={15} />
        <span>{actionError}</span>
        <button
          type="button"
          class="icon-btn"
          onclick={() => (actionError = null)}
          aria-label="إغلاق التنبيه"
        >
          <Icon name="x" size={13} />
        </button>
      </div>
    {/if}

    <footer class="composer-wrap">
      {#if !ready}
        <div class="composer-warning">
          <Icon name="info" size={16} />
          <span>المساعد غير مفعّل بعد. أضف المزوّد والمفتاح من الإعدادات لبدء المحادثة.</span>
          <button type="button" class="btn btn-soft btn-sm" onclick={openSettings}>
            الإعدادات
          </button>
        </div>
      {:else}
        <form
          class="composer"
          onsubmit={(e) => {
            e.preventDefault();
            void send();
          }}
        >
          <textarea
            class="composer-input"
            bind:this={textarea}
            bind:value={input}
            oninput={resizeInput}
            onkeydown={onKeydown}
            rows="1"
            placeholder="اكتب سؤالك عن بياناتك الدراسية…"
            aria-label="رسالة المساعد"
          ></textarea>

          {#if assistant.streaming}
            <button
              type="button"
              class="btn btn-outline btn-icon composer-btn"
              onclick={() => assistant.cancel()}
              disabled={assistant.stopping}
              title={assistant.stopping ? 'جارٍ الإيقاف…' : 'إيقاف التوليد'}
              aria-label="إيقاف التوليد"
            >
              {#if assistant.stopping}
                <span class="spinner spinner-sm"></span>
              {:else}
                <Icon name="stop" size={16} />
              {/if}
            </button>
          {:else}
            <button
              type="submit"
              class="btn btn-primary btn-icon composer-btn"
              disabled={!input.trim()}
              title="إرسال (Enter)"
              aria-label="إرسال"
            >
              <span class="flip"><Icon name="send" size={17} /></span>
            </button>
          {/if}
        </form>

        <div class="composer-hint">
          <span>Enter للإرسال • Shift+Enter لسطر جديد</span>
          {#if assistant.settings.supportsTools === false}
            <span class="hint-warn">
              <Icon name="info" size={13} /> المزوّد لا يدعم الأدوات — يعمل المساعد بوضع السياق
              المختصر.
            </span>
          {:else if assistant.settings.redactPersonal}
            <span class="hint-ok">
              <Icon name="shield" size={13} /> البيانات الشخصية مخفية قبل الإرسال.
            </span>
          {:else}
            <span class="hint-warn">
              <Icon name="shield" size={13} /> إخفاء البيانات الشخصية متوقف.
            </span>
          {/if}
        </div>
      {/if}
    </footer>
  </section>
</div>

<style>
  .assistant {
    display: flex;
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }

  /* ------------------------------------------------------- conversations */
  .conv-panel {
    flex: none;
    width: 228px;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: color-mix(in srgb, var(--bg-soft) 55%, var(--bg));
    border-inline-end: 1px solid var(--border);
  }
  .cp-head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 14px 12px 10px;
  }
  .cp-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
  }
  .cp-title :global(.icon) {
    color: var(--accent);
  }
  .conv-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .conv-empty {
    padding: 22px 8px;
    text-align: center;
    color: var(--text-faint);
    line-height: 1.9;
  }
  .conv-item {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 5px;
    border-radius: 10px;
    border: 1px solid transparent;
  }
  .conv-item:hover {
    background: var(--bg-hover);
  }
  .conv-item.active {
    background: var(--bg-elevated);
    border-color: var(--border);
    box-shadow: var(--shadow-sm);
  }
  .conv-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 3px 6px;
    border: none;
    background: transparent;
    text-align: start;
    color: inherit;
  }
  .conv-main:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .conv-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .conv-time {
    font-size: 10.5px;
    color: var(--text-faint);
  }
  .conv-actions {
    flex: none;
    display: flex;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.12s ease;
  }
  .conv-item:hover .conv-actions,
  .conv-item.active .conv-actions,
  .conv-item:focus-within .conv-actions {
    opacity: 1;
  }
  .conv-confirm {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .rename-input {
    flex: 1;
    min-width: 0;
  }
  .icon-btn {
    flex: none;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--text-faint);
    transition:
      background-color 0.12s ease,
      color 0.12s ease;
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--bg-soft-2);
    color: var(--text);
  }
  .icon-btn.danger:hover:not(:disabled) {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .icon-btn.active {
    background: var(--accent-soft);
    color: var(--accent);
  }

  /* ---------------------------------------------------------------- chat */
  .chat {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  .head-actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .chat-head .icon-btn {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    color: var(--text-muted);
  }
  .chat-head .icon-btn:hover:not(:disabled) {
    background: var(--bg-soft);
    color: var(--text);
  }
  .history-pop {
    position: absolute;
    z-index: 30;
    top: 54px;
    inset-inline-start: 8px;
    inset-inline-end: 8px;
    max-height: min(340px, 66%);
    display: flex;
    flex-direction: column;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 14px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    animation: fade-in 0.15s ease;
  }
  .history-head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 10px 12px 8px;
    border-bottom: 1px solid var(--border);
  }
  .history-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
  }
  .history-title :global(.icon) {
    color: var(--accent);
  }
  .history-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 8px 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .chat-head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 56px;
    padding: 10px 22px;
    border-bottom: 1px solid var(--border);
  }
  .chat-title-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .chat-title {
    font-size: 14.5px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chat-model {
    display: inline-block;
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    vertical-align: middle;
    flex: none;
  }

  .thread {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    padding: 20px 24px;
  }
  .center-load {
    flex: 1;
    display: grid;
    place-items: center;
    color: var(--accent);
  }
  .thread-inner {
    flex: 1 0 auto;
    width: 100%;
    max-width: 840px;
    margin-inline: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .welcome,
  .setup-wrap {
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 16px 0;
  }
  .welcome-icon,
  .setup-icon {
    width: 64px;
    height: 64px;
    border-radius: 20px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
    box-shadow: 0 16px 36px -16px rgba(217, 82, 10, 0.7);
    margin-bottom: 14px;
  }
  .welcome h2,
  .setup-card h2 {
    font-size: 22px;
    font-weight: 800;
    line-height: 1.4;
  }
  .welcome p {
    max-width: 540px;
    margin-top: 6px;
    font-size: 14px;
    line-height: 1.9;
  }
  .suggestion-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 8px;
    width: 100%;
    max-width: 640px;
    margin-top: 22px;
  }
  .suggestion {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 14px;
    border-radius: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text);
    font-size: 13px;
    font-weight: 500;
    line-height: 1.6;
    text-align: start;
    box-shadow: var(--shadow-sm);
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease,
      transform 0.12s ease;
  }
  .suggestion:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
    transform: translateY(-1px);
  }
  .suggestion :global(.icon) {
    flex: none;
    color: var(--accent);
    transform: scaleX(-1);
  }

  .setup-card {
    max-width: 570px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 28px 26px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 20px;
    box-shadow: var(--shadow-md);
  }
  .setup-card p {
    font-size: 13.5px;
    line-height: 1.9;
  }
  .setup-steps {
    list-style: none;
    margin: 8px 0 8px;
    padding: 0;
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: start;
  }
  .setup-steps li {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    font-size: 13px;
    color: var(--text-muted);
    line-height: 1.75;
  }
  .setup-steps li > span {
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 12.5px;
    font-weight: 800;
  }
  .setup-steps strong {
    color: var(--text);
  }

  /* ------------------------------------------------------------ messages */
  .msg-row {
    display: flex;
    width: 100%;
    animation: fade-in 0.2s ease;
  }
  .user-row {
    justify-content: flex-start;
  }
  .user-bubble {
    max-width: 82%;
    padding: 10px 15px;
    border-radius: 16px;
    border-start-start-radius: 5px;
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 24%, transparent);
    color: var(--text);
    font-size: 14.5px;
    line-height: 1.8;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .user-bubble.is-pending {
    opacity: 0.75;
  }

  .assistant-row {
    align-items: flex-start;
    gap: 10px;
  }
  .avatar-ai {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
    box-shadow: 0 8px 18px -10px rgba(217, 82, 10, 0.8);
    margin-top: 2px;
  }
  .assistant-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .assistant-bubble {
    display: block;
    width: fit-content;
    max-width: 100%;
    padding: 11px 16px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 16px;
    border-start-start-radius: 5px;
    box-shadow: var(--shadow-sm);
  }
  .assistant-bubble.is-streaming {
    border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  }
  .typing {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 2px;
  }
  .typing span {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-faint);
    animation: typing-bounce 1.2s ease-in-out infinite;
  }
  .typing span:nth-child(2) {
    animation-delay: 0.15s;
  }
  .typing span:nth-child(3) {
    animation-delay: 0.3s;
  }
  .caret {
    display: inline-block;
    width: 7px;
    height: 15px;
    margin-inline-start: 3px;
    vertical-align: -2px;
    border-radius: 2px;
    background: var(--accent);
    animation: caret-blink 0.9s steps(2, start) infinite;
  }
  .msg-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .tool-row {
    padding-inline-start: 42px;
  }
  .tool-card {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    width: fit-content;
    max-width: 580px;
    padding: 9px 12px;
    background: var(--bg-soft);
    border: 1px solid var(--border);
    border-radius: 12px;
  }
  .tool-ic {
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text-muted);
  }
  .tool-card.is-running .tool-ic {
    color: var(--accent);
  }
  .tool-card.is-done .tool-ic {
    color: var(--success);
  }
  .tool-card.is-error .tool-ic {
    color: var(--danger);
  }
  .tool-body {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .tool-top {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 8px;
  }
  .tool-label {
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
  }
  .tool-name {
    font-family: Consolas, 'Courier New', monospace;
    font-size: 10.5px;
    color: var(--text-faint);
  }
  .tool-summary {
    font-size: 12.5px;
    color: var(--text-muted);
    line-height: 1.6;
    overflow-wrap: anywhere;
  }

  .error-row {
    padding-inline-start: 42px;
  }
  .error-card {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    width: fit-content;
    max-width: 620px;
    padding: 11px 14px;
    border-radius: 12px;
    background: var(--danger-soft);
    border: 1px solid color-mix(in srgb, var(--danger) 24%, transparent);
    color: var(--danger);
    font-size: 13.5px;
    line-height: 1.75;
  }
  .error-card :global(.icon) {
    flex: none;
    margin-top: 3px;
  }
  .error-msg {
    overflow-wrap: anywhere;
  }
  .error-code {
    margin-top: 2px;
    font-family: Consolas, 'Courier New', monospace;
    font-size: 10.5px;
    opacity: 0.75;
  }

  .action-error {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 22px 4px;
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 12.5px;
    line-height: 1.6;
  }
  .action-error > span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  /* ------------------------------------------------------------ composer */
  .composer-wrap {
    flex: none;
    padding: 12px 22px 12px;
    border-top: 1px solid var(--border);
    background: var(--bg);
  }
  .composer {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    width: 100%;
    max-width: 840px;
    margin-inline: auto;
    padding: 7px 8px 7px 14px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 16px;
    box-shadow: var(--shadow-sm);
    transition:
      border-color 0.15s ease,
      box-shadow 0.15s ease;
  }
  .composer:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .composer-input {
    flex: 1;
    min-width: 0;
    min-height: 26px;
    max-height: 168px;
    padding: 8px 2px;
    border: none;
    outline: none;
    background: transparent;
    resize: none;
    font-size: 14.5px;
    line-height: 1.7;
    color: var(--text);
    scrollbar-width: thin;
  }
  .composer-input::placeholder {
    color: var(--text-faint);
  }
  .composer-btn {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 12px;
  }
  .flip {
    display: inline-flex;
    transform: scaleX(-1);
  }
  .composer-hint {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 4px 12px;
    width: 100%;
    max-width: 840px;
    margin: 7px auto 0;
    font-size: 11.5px;
    color: var(--text-faint);
  }
  .hint-ok,
  .hint-warn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .hint-ok :global(.icon) {
    color: var(--success);
  }
  .hint-warn {
    color: var(--warn);
  }
  .composer-warning {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    max-width: 840px;
    margin-inline: auto;
    padding: 10px 14px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--text);
    font-size: 13px;
    line-height: 1.7;
  }
  .composer-warning :global(.icon) {
    flex: none;
    color: var(--accent);
  }
  .composer-warning > span {
    flex: 1;
    min-width: 0;
  }

  @keyframes typing-bounce {
    0%,
    60%,
    100% {
      transform: translateY(0);
      opacity: 0.45;
    }
    30% {
      transform: translateY(-4px);
      opacity: 1;
    }
  }
  @keyframes caret-blink {
    to {
      visibility: hidden;
    }
  }

  /* ------------------------------------------------------------ compact dock */
  .is-compact .chat-head {
    min-height: 48px;
    padding: 8px 10px;
    gap: 6px;
  }
  .is-compact .chat-title {
    font-size: 13px;
  }
  .is-compact .chat-model {
    display: none;
  }
  .is-compact .md :global(.md-table) {
    min-width: 330px;
  }
  .is-compact .thread {
    padding: 12px;
  }
  .is-compact .thread-inner {
    gap: 10px;
  }
  .is-compact .welcome,
  .is-compact .setup-wrap {
    padding: 8px 0;
  }
  .is-compact .welcome-icon,
  .is-compact .setup-icon {
    width: 46px;
    height: 46px;
    border-radius: 14px;
    margin-bottom: 8px;
  }
  .is-compact .welcome-icon :global(.icon),
  .is-compact .setup-icon :global(.icon) {
    width: 22px;
    height: 22px;
  }
  .is-compact .welcome h2,
  .is-compact .setup-card h2 {
    font-size: 18px;
  }
  .is-compact .welcome p {
    font-size: 13px;
    line-height: 1.8;
  }
  .is-compact .suggestion-grid {
    grid-template-columns: 1fr;
    gap: 6px;
    margin-top: 14px;
    max-width: 100%;
  }
  .is-compact .suggestion {
    padding: 8px 11px;
    font-size: 12.5px;
  }
  .is-compact .setup-card {
    padding: 16px 14px;
    gap: 8px;
    border-radius: 16px;
  }
  .is-compact .setup-steps {
    display: none;
  }
  .is-compact .setup-card p {
    font-size: 12.5px;
    line-height: 1.8;
  }
  .is-compact .user-bubble {
    max-width: 90%;
    font-size: 13.5px;
    padding: 8px 12px;
  }
  .is-compact .avatar-ai {
    width: 28px;
    height: 28px;
    border-radius: 9px;
  }
  .is-compact .assistant-bubble {
    padding: 9px 12px;
    border-radius: 14px;
  }
  .is-compact .md {
    font-size: 13.5px;
    line-height: 1.8;
  }
  .is-compact .tool-row,
  .is-compact .error-row {
    padding-inline-start: 36px;
  }
  .is-compact .tool-card {
    max-width: 100%;
  }
  .is-compact .composer-wrap {
    padding: 8px 10px 10px;
  }
  .is-compact .composer {
    padding: 5px 6px 5px 10px;
    border-radius: 14px;
  }
  .is-compact .composer-input {
    font-size: 13.5px;
    padding: 6px 2px;
  }
  .is-compact .composer-btn {
    width: 36px;
    height: 36px;
    border-radius: 10px;
  }
  .is-compact .composer-hint {
    margin-top: 5px;
    font-size: 10.5px;
  }
  .is-compact .composer-hint > span:first-child {
    display: none;
  }
  .is-compact .composer-warning {
    padding: 8px 10px;
    font-size: 12px;
  }
  .is-compact .action-error {
    margin: 0 10px 4px;
  }

  @media (max-width: 1100px) {
    .conv-panel {
      width: 200px;
    }
    .assistant:not(.is-compact) .chat-model {
      display: none;
    }
  }
  @media (max-width: 900px) {
    .conv-panel {
      width: 176px;
    }
    .thread {
      padding: 16px 16px;
    }
    .chat-head {
      padding: 10px 16px;
    }
    .composer-wrap {
      padding: 10px 16px;
    }
  }
  @media (max-width: 899px) {
    .assistant {
      position: relative;
    }
    .assistant:not(.is-compact) .conv-panel {
      position: absolute;
      top: 0;
      bottom: 0;
      inset-inline-start: 0;
      z-index: 40;
      width: min(84%, 310px);
      transform: translateX(105%);
      transition: transform 0.24s cubic-bezier(0.2, 0.8, 0.2, 1);
      box-shadow: var(--shadow-lg);
      border-inline-end: none;
      border-inline-start: 1px solid var(--border);
      background: var(--bg);
      visibility: hidden;
    }
    .assistant:not(.is-compact) .conv-panel.mobile-open {
      transform: translateX(0);
      visibility: visible;
    }
    .drawer-backdrop {
      position: absolute;
      inset: 0;
      z-index: 30;
      padding: 0;
      border: none;
      background: rgba(15, 17, 21, 0.46);
      backdrop-filter: blur(2px);
    }
    .assistant:not(.is-compact) .chat {
      flex: 1;
      min-width: 0;
      width: 100%;
    }
    .chat-head {
      min-height: calc(56px + env(safe-area-inset-top, 0px));
      padding: calc(8px + env(safe-area-inset-top, 0px)) 12px 8px;
      background: var(--bg);
    }
    .chat-title {
      font-size: 15.5px;
    }
    .mobile-drawer-btn,
    .mobile-back-btn {
      width: 40px;
      height: 40px;
      border-radius: 12px;
      background: var(--bg-soft);
      color: var(--text);
    }
    .head-actions {
      gap: 4px;
    }
    .head-actions .icon-btn {
      width: 40px;
      height: 40px;
      border-radius: 12px;
    }
    .thread {
      padding: 14px 12px;
    }
    .composer-wrap {
      padding: 8px 12px calc(10px + env(safe-area-inset-bottom, 0px));
      background: var(--bg);
    }
    .conv-list {
      padding: 0 10px calc(14px + env(safe-area-inset-bottom, 0px));
    }
    .conv-item {
      padding: 6px 6px;
    }
    .conv-actions {
      opacity: 1;
    }
    .suggestion-grid {
      grid-template-columns: 1fr;
    }
    .welcome h2,
    .setup-card h2 {
      font-size: 21px;
    }
    .welcome p,
    .setup-card p {
      font-size: 14.5px;
    }
  }
</style>
