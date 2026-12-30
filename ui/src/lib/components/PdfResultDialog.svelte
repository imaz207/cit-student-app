<script lang="ts">
  import { app } from '../stores/app.svelte';
  import Icon from './Icon.svelte';

  function close(): void {
    app.pdfResult = null;
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && app.pdfResult) close();
  }

  async function share(): Promise<void> {
    await app.sharePdfResult();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if app.pdfResult}
  {@const res = app.pdfResult}
  <div class="pdf-overlay" role="presentation">
    <button type="button" class="pdf-backdrop" onclick={close} aria-label="إغلاق النافذة" tabindex="-1"></button>
    <div
      class="pdf-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="pdf-dialog-title"
      tabindex="-1"
    >
      <div class="pdf-icon"><Icon name="check" size={26} /></div>
      <h2 id="pdf-dialog-title">تم إنشاء ملف PDF بنجاح</h2>
      {#if app.isAndroid}
        <p class="pdf-sub">
          حُفظ المستند المصمم في مجلد التنزيلات ضمن <span class="ltr">Downloads/CIT Student</span>.
        </p>
      {:else}
        <p class="pdf-sub">حُفظ المستند المصمم في مجلد المستندات ضمن <span class="ltr">CIT Student</span>.</p>
      {/if}

      <div class="pdf-file">
        <span class="pdf-file-ic"><Icon name="printer" size={17} /></span>
        <div class="pdf-file-info">
          <span class="pdf-file-name" dir="auto">{res.fileName}</span>
          <span class="pdf-file-path ltr" dir="ltr" title={res.path}>
            {app.isAndroid ? 'Downloads/CIT Student' : res.path}
          </span>
        </div>
      </div>

      <div class="pdf-actions">
        <button type="button" class="btn btn-primary" onclick={() => app.openPdfResult()}>
          <Icon name="expand" size={15} /> {app.isAndroid ? 'معاينة الملف' : 'فتح الملف'}
        </button>
        {#if app.isAndroid}
          <button type="button" class="btn btn-outline" onclick={share}>
            <Icon name="share" size={15} /> مشاركة
          </button>
        {/if}
        <button type="button" class="btn btn-outline" onclick={close}>إغلاق</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .pdf-overlay {
    position: fixed;
    inset: 0;
    z-index: 300;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: max(16px, env(safe-area-inset-top, 0px)) 16px
      max(16px, env(safe-area-inset-bottom, 0px));
    overflow-y: auto;
    -webkit-overflow-scrolling: touch;
    animation: overlay-in 0.18s ease;
  }
  .pdf-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: none;
    background: rgba(15, 17, 21, 0.45);
    backdrop-filter: blur(3px);
    cursor: default;
  }
  .pdf-dialog {
    position: relative;
    z-index: 1;
    width: min(470px, 100%);
    max-height: calc(100dvh - 32px);
    overflow-y: auto;
    margin: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 8px;
    padding: 26px 24px 22px;
    border-radius: 22px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    animation: dialog-in 0.22s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .pdf-icon {
    width: 58px;
    height: 58px;
    border-radius: 18px;
    display: grid;
    place-items: center;
    background: var(--success-soft);
    color: var(--success);
    margin-bottom: 4px;
  }
  h2 {
    font-size: 19px;
    font-weight: 800;
    line-height: 1.45;
    color: var(--text);
  }
  .pdf-sub {
    font-size: 13px;
    line-height: 1.8;
    color: var(--text-muted);
    max-width: 360px;
  }
  .pdf-file {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    margin-top: 8px;
    padding: 10px 12px;
    border-radius: 13px;
    background: var(--bg-soft);
    text-align: start;
  }
  .pdf-file-ic {
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .pdf-file-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    line-height: 1.5;
  }
  .pdf-file-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .pdf-file-path {
    font-size: 11px;
    color: var(--text-faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    direction: ltr;
    unicode-bidi: plaintext;
    text-align: left;
    max-width: 100%;
  }
  .pdf-actions {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 14px;
    width: 100%;
  }
  .pdf-actions .btn {
    flex: 1 1 130px;
    min-width: 0;
  }
  @media (max-width: 480px) {
    .pdf-overlay {
      align-items: flex-start;
    }
    .pdf-dialog {
      padding: 22px 18px 18px;
      border-radius: 20px;
    }
    .pdf-icon {
      width: 52px;
      height: 52px;
      border-radius: 16px;
    }
    h2 {
      font-size: 18px;
    }
    .pdf-file {
      padding: 9px 10px;
    }
    .pdf-actions {
      flex-direction: column;
      align-items: stretch;
    }
    .pdf-actions .btn {
      flex: none;
      width: 100%;
    }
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
</style>
