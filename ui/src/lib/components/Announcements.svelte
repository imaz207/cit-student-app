<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../stores/app.svelte';
  import { fmtText, formatAnnouncementDate, formatDateTime, normalizeAr, splitLines } from '../format';
  import type { Announcement } from '../types';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  let query = $state('');
  let category = $state('all');
  let detail = $state<Announcement | null>(null);
  let lastFocusNonce = 0;

  const items = $derived(app.announcements);
  const categories = $derived(
    Array.from(new Set(items.map((a) => a.category.trim()).filter((c) => c.length > 0))),
  );
  const filtered = $derived.by(() => {
    const q = normalizeAr(query);
    return items.filter((a) => {
      if (category !== 'all' && a.category.trim() !== category) return false;
      if (!q) return true;
      return (
        normalizeAr(a.title).includes(q) ||
        normalizeAr(a.excerpt).includes(q) ||
        normalizeAr(a.category).includes(q) ||
        normalizeAr(a.body ?? '').includes(q)
      );
    });
  });

  const detailLines = $derived.by(() => {
    if (!detail) return [];
    const body = splitLines(detail.body ?? '');
    if (body.length > 0) return body;
    return splitLines(detail.excerpt);
  });

  onMount(() => {
    void app.loadAnnouncements();
    const checked = app.announcementsCheckedAt;
    const stale = !checked || Date.now() / 1000 - checked > 30 * 60;
    if ((app.announcements.length === 0 || stale) && !app.announcementsSyncing) {
      void app.syncAnnouncements(false);
    }
  });

  $effect(() => {
    const focus = app.announcementFocus;
    if (!focus || focus.nonce === lastFocusNonce) return;
    lastFocusNonce = focus.nonce;
    const match = app.announcements.find((a) => a.id === focus.id);
    if (match) detail = match;
  });

  // Render the detail overlay under <body> so it is positioned against the
  // real viewport instead of the animated/scrollable screen container (which
  // otherwise breaks position: fixed and hides the dialog off-screen).
  let overlayEl = $state<HTMLDivElement | null>(null);
  $effect(() => {
    const el = overlayEl;
    if (!el) return;
    document.body.appendChild(el);
    return () => {
      el.remove();
    };
  });

  function openDetail(a: Announcement): void {
    detail = a;
  }

  function closeDetail(): void {
    detail = null;
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && detail) {
      e.preventDefault();
      closeDetail();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="page ann-page">
  <section class="ann-head">
    <div class="ann-head-main">
      <div class="ann-kicker"><Icon name="megaphone" size={15} /> لوحة إعلانات الكلية</div>
      <h2 class="ann-title">آخر إعلانات كلية التقنية الصناعية — مصراتة</h2>
      <p class="ann-sub">
        تُجلب الإعلانات من الموقع الرسمي <span class="ltr">cit.edu.ly</span> وتُحفظ محلياً للاطلاع
        دون اتصال. تعرض هذه الصفحة النصوص فقط دون صور.
      </p>
      <div class="ann-meta">
        <span class="chip chip-accent"><Icon name="globe" size={12} /> المصدر: الموقع الرسمي للكلية</span>
        {#if app.announcementsCheckedAt}
          <span class="chip"><Icon name="clock" size={12} /> آخر تحديث: {formatDateTime(app.announcementsCheckedAt)}</span>
        {/if}
      </div>
    </div>
    <button
      type="button"
      class="btn btn-primary ann-sync"
      onclick={() => app.syncAnnouncements(true)}
      disabled={app.announcementsSyncing}
    >
      {#if app.announcementsSyncing}
        <span class="spinner spinner-sm"></span>
        جارٍ التحديث…
      {:else}
        <Icon name="refresh" size={16} />
        تحديث الإعلانات
      {/if}
    </button>
  </section>

  {#if app.announcementsError}
    <div class="ann-error" role="alert">
      <Icon name="alert" size={17} />
      <div class="ann-error-text">
        <strong>تعذّر تحديث الإعلانات الآن</strong>
        <span>{app.announcementsError}{app.announcements.length > 0 ? ' — يتم عرض آخر إعلانات محفوظة.' : ''}</span>
      </div>
      <button type="button" class="btn btn-outline btn-sm" onclick={() => app.syncAnnouncements(true)}>
        إعادة المحاولة
      </button>
    </div>
  {/if}

  {#if items.length === 0}
    <div class="card">
      {#if app.announcementsSyncing}
        <div class="ann-loading">
          <span class="spinner spinner-lg"></span>
          <p class="small muted">جارٍ جلب الإعلانات من الموقع الرسمي للكلية…</p>
        </div>
      {:else}
        <EmptyState
          icon="megaphone"
          tone="warn"
          title="لا توجد إعلانات محمّلة"
          message={app.announcementsError
            ? 'تعذّر الاتصال بموقع الكلية. تحقق من اتصالك بالإنترنت ثم أعد المحاولة.'
            : 'لم تُنشر إعلانات على الموقع الرسمي للكلية بعد، أو لم يتم جلبها. اضغط تحديث لجلبها.'}
          actionLabel="تحديث الإعلانات"
          onAction={() => app.syncAnnouncements(true)}
        />
      {/if}
    </div>
  {:else}
    <div class="ann-tools">
      <div class="ann-search">
        <span class="ann-search-ic"><Icon name="search" size={15} /></span>
        <input
          class="input input-sm with-search"
          type="search"
          placeholder="ابحث في الإعلانات…"
          bind:value={query}
          aria-label="بحث في الإعلانات"
        />
      </div>
      {#if categories.length > 1}
        <div class="ann-cats" role="radiogroup" aria-label="تصنيف الإعلانات">
          <button
            type="button"
            class={{ 'ann-cat': true, active: category === 'all' }}
            onclick={() => (category = 'all')}
          >
            الكل
          </button>
          {#each categories as cat (cat)}
            <button
              type="button"
              class={{ 'ann-cat': true, active: category === cat }}
              onclick={() => (category = cat)}
            >
              {cat}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    {#if filtered.length === 0}
      <div class="card">
        <EmptyState
          compact
          icon="search"
          title="لا توجد نتائج"
          message="لا يوجد إعلان يطابق بحثك أو التصنيف المحدد."
        />
      </div>
    {:else}
      <div class="ann-list">
        {#each filtered as a (a.id)}
          <article class="card ann-card">
            <div class="ann-card-top">
              <div class="ann-card-tags">
                {#if a.category.trim()}
                  <span class="chip chip-accent">{a.category}</span>
                {/if}
                {#if formatAnnouncementDate(a.dateText, a.publishedAt)}
                  <span class="ann-date">
                    <Icon name="calendar" size={13} />
                    {formatAnnouncementDate(a.dateText, a.publishedAt)}
                  </span>
                {/if}
              </div>
            </div>
            <h3 class="ann-card-title">{fmtText(a.title)}</h3>
            {#if a.excerpt.trim()}
              <p class="ann-card-excerpt">{a.excerpt}</p>
            {/if}
            <div class="ann-card-foot">
              <button type="button" class="btn btn-outline btn-sm" onclick={() => openDetail(a)}>
                <Icon name="eye" size={15} /> قراءة التفاصيل
              </button>
              <button type="button" class="ann-link" onclick={() => app.openAnnouncement(a.id)}>
                <Icon name="globe" size={14} /> المصدر على موقع الكلية
              </button>
            </div>
          </article>
        {/each}
      </div>
    {/if}
  {/if}
</div>

{#if detail}
  <div class="ann-overlay" role="presentation" bind:this={overlayEl}>
    <button type="button" class="ann-backdrop" onclick={closeDetail} aria-label="إغلاق التفاصيل" tabindex="-1"></button>
    <div class="ann-dialog" role="dialog" aria-modal="true" aria-labelledby="ann-dialog-title">
      <div class="ann-dialog-head">
        <div class="ann-dialog-tags">
          {#if detail.category.trim()}
            <span class="chip chip-accent">{detail.category}</span>
          {/if}
          {#if formatAnnouncementDate(detail.dateText, detail.publishedAt)}
            <span class="ann-date">
              <Icon name="calendar" size={13} />
              {formatAnnouncementDate(detail.dateText, detail.publishedAt)}
            </span>
          {/if}
        </div>
        <button type="button" class="btn btn-ghost btn-icon btn-sm" onclick={closeDetail} aria-label="إغلاق">
          <Icon name="x" size={17} />
        </button>
      </div>
      <h2 id="ann-dialog-title" class="ann-dialog-title">{fmtText(detail.title)}</h2>
      <div class="ann-dialog-body">
        {#if detailLines.length > 0}
          {#each detailLines as line, i (i)}
            <p>{line}</p>
          {/each}
        {:else}
          <p class="muted">لم يُنشر نص تفصيلي لهذا الإعلان. يمكنك الاطلاع على الإعلان في موقع الكلية.</p>
        {/if}
      </div>
      <div class="ann-dialog-foot">
        <span class="ann-source"><Icon name="globe" size={14} /> المصدر الرسمي: <span class="ltr">cit.edu.ly</span></span>
        <div class="ann-dialog-actions">
          <button type="button" class="btn btn-outline btn-sm" onclick={() => app.openAnnouncement(detail!.id)}>
            فتح في الموقع
          </button>
          <button type="button" class="btn btn-primary btn-sm" onclick={closeDetail}>إغلاق</button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .ann-page {
    max-width: 980px;
  }
  .ann-head {
    position: relative;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 18px;
    padding: 22px 24px;
    border-radius: 20px;
    overflow: hidden;
    color: var(--hero-text);
    background: var(--hero-bg);
    border: 1px solid var(--hero-border);
    box-shadow: var(--hero-shadow);
  }
  .ann-head-main {
    min-width: 0;
  }
  .ann-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--hero-accent);
  }
  .ann-title {
    margin-top: 4px;
    font-size: 21px;
    font-weight: 800;
    line-height: 1.5;
    color: var(--hero-text);
    overflow-wrap: anywhere;
  }
  .ann-sub {
    margin-top: 6px;
    max-width: 620px;
    font-size: 13px;
    line-height: 1.85;
    color: var(--hero-muted);
  }
  .ann-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .ann-meta .chip:not(.chip-accent) {
    background: var(--hero-chip-bg);
    border-color: var(--hero-chip-border);
    color: var(--hero-chip-text);
  }
  .ann-sync {
    flex: none;
  }
  .ann-error {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 14px;
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 13px;
    line-height: 1.7;
  }
  .ann-error :global(.icon) {
    flex: none;
  }
  .ann-error-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .ann-error-text span {
    color: var(--text-muted);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }
  .ann-loading {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    padding: 44px 20px;
  }
  .ann-tools {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }
  .ann-search {
    position: relative;
    flex: 1 1 240px;
    max-width: 380px;
  }
  .ann-search-ic {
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
    width: 100%;
  }
  .ann-cats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .ann-cat {
    height: 30px;
    padding: 0 12px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--bg-elevated);
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
    transition:
      background-color 0.15s ease,
      color 0.15s ease,
      border-color 0.15s ease;
  }
  .ann-cat:hover {
    color: var(--text);
    border-color: var(--border-strong);
  }
  .ann-cat.active {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
    color: var(--accent);
  }
  .ann-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .ann-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 18px 20px;
  }
  .ann-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .ann-card-tags,
  .ann-dialog-tags {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .ann-date {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--text-muted);
  }
  .ann-card-title {
    font-size: 16px;
    font-weight: 700;
    line-height: 1.65;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .ann-card-excerpt {
    font-size: 13.5px;
    line-height: 1.9;
    color: var(--text-muted);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .ann-card-foot {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 4px;
  }
  .ann-link {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
    padding: 4px 2px;
    transition: color 0.15s ease;
  }
  .ann-link:hover {
    color: var(--accent);
  }

  .ann-overlay {
    position: fixed;
    inset: 0;
    z-index: 320;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: max(16px, env(safe-area-inset-top, 0px)) 16px
      max(16px, env(safe-area-inset-bottom, 0px));
    overflow-y: auto;
    -webkit-overflow-scrolling: touch;
    animation: overlay-in 0.18s ease;
  }
  .ann-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: none;
    background: rgba(15, 17, 21, 0.48);
    backdrop-filter: blur(3px);
    cursor: default;
  }
  .ann-dialog {
    position: relative;
    z-index: 1;
    width: min(640px, 100%);
    max-height: calc(100dvh - 32px);
    margin: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px 22px 18px;
    border-radius: 20px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    animation: dialog-in 0.22s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .ann-dialog-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }
  .ann-dialog-title {
    font-size: 18px;
    font-weight: 800;
    line-height: 1.6;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .ann-dialog-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    border-radius: 13px;
    background: var(--bg-soft);
    font-size: 13.5px;
    line-height: 1.95;
    color: var(--text);
  }
  .ann-dialog-body p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .ann-dialog-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 4px;
  }
  .ann-source {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    color: var(--text-faint);
  }
  .ann-dialog-actions {
    display: flex;
    gap: 8px;
  }
  @keyframes overlay-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
  @keyframes dialog-in {
    from {
      opacity: 0;
      transform: translateY(12px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @media (max-width: 760px) {
    .ann-head {
      flex-direction: column;
      align-items: flex-start;
    }
    .ann-overlay {
      align-items: flex-start;
    }
    .ann-dialog {
      padding: 16px 16px 14px;
      border-radius: 18px;
    }
    .ann-dialog-title {
      font-size: 16.5px;
    }
    .ann-dialog-foot {
      flex-direction: column;
      align-items: stretch;
    }
    .ann-dialog-actions {
      width: 100%;
    }
    .ann-dialog-actions .btn {
      flex: 1;
    }
  }
</style>
