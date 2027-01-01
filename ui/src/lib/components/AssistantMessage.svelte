<script lang="ts">
  import { TOOL_LABELS } from '../format';
  import { renderMarkdown } from '../markdown';
  import type { TimelineItem } from '../stores/assistant.svelte';
  import Icon from './Icon.svelte';

  let { item }: { item: TimelineItem } = $props();
</script>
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

<style>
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

  :global(.is-compact) .md :global(.md-table) {
    min-width: 330px;
  }
  :global(.is-compact) .user-bubble {
    max-width: 90%;
    font-size: 13.5px;
    padding: 8px 12px;
  }
  :global(.is-compact) .avatar-ai {
    width: 28px;
    height: 28px;
    border-radius: 9px;
  }
  :global(.is-compact) .assistant-bubble {
    padding: 9px 12px;
    border-radius: 14px;
  }
  :global(.is-compact) .md {
    font-size: 13.5px;
    line-height: 1.8;
  }
  :global(.is-compact) .tool-row,
  :global(.is-compact) .error-row {
    padding-inline-start: 36px;
  }
  :global(.is-compact) .tool-card {
    max-width: 100%;
  }
</style>
