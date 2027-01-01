import { afterEach, describe, expect, it, vi } from 'vitest';
import { api } from '../api';
import type { ChatMessage, TurnEvent } from '../types';
import { assistant, defaultAiSettings, messagesToTimeline } from './assistant.svelte';

function row(overrides: Partial<ChatMessage>): ChatMessage {
  return {
    id: 'm1',
    conversationId: 'c1',
    role: 'user',
    content: '',
    name: null,
    toolCallId: null,
    metaJson: null,
    createdAt: 0,
    ...overrides,
  };
}

afterEach(() => {
  assistant.reset();
  vi.restoreAllMocks();
});

describe('assistant defaults', () => {
  it('starts with no provider/model, contact excluded and personal redaction on', () => {
    const settings = defaultAiSettings();
    expect(settings.providerId).toBe('');
    expect(settings.model).toBe('');
    expect(settings.includeContact).toBe(false);
    expect(settings.redactPersonal).toBe(true);
  });
});

describe('messagesToTimeline', () => {
  it('maps user, assistant and tool rows while pairing tool results by call id', () => {
    const rows: ChatMessage[] = [
      row({ id: 'u1', role: 'user', content: 'مرحبا' }),
      row({
        id: 'a1',
        role: 'assistant',
        content: 'سأتحقق',
        metaJson: JSON.stringify({ toolCalls: [{ id: 'call1', name: 'get_overview' }] }),
      }),
      row({
        id: 't1',
        role: 'tool',
        name: 'get_overview',
        toolCallId: 'call1',
        metaJson: JSON.stringify({ ok: true, summary: 'تم' }),
      }),
    ];
    const timeline = messagesToTimeline(rows);
    expect(timeline.map((item) => item.kind)).toEqual(['user', 'assistant', 'tool']);
    const tool = timeline[2];
    expect(tool).toMatchObject({
      kind: 'tool',
      id: 't1',
      name: 'get_overview',
      status: 'done',
      summary: 'تم',
    });
  });

  it('marks an unanswered tool call as failed and tolerates invalid metadata', () => {
    const rows: ChatMessage[] = [
      row({
        id: 'a1',
        role: 'assistant',
        content: '',
        metaJson: JSON.stringify({ toolCalls: [{ id: 'call1', name: 'get_exams' }] }),
      }),
      row({ id: 'x', role: 'assistant', content: 'رد', metaJson: 'not-json' }),
    ];
    const timeline = messagesToTimeline(rows);
    expect(timeline).toHaveLength(2);
    expect(timeline[0]).toMatchObject({ kind: 'tool', status: 'error' });
    expect(timeline[1]).toMatchObject({ kind: 'assistant', content: 'رد' });
  });
});

describe('assistant streaming reducer', () => {
  it('accumulates text and completes a turn on done', async () => {
    vi.spyOn(api, 'assistantSend').mockResolvedValue(undefined);
    vi.spyOn(api, 'assistantListConversations').mockResolvedValue([]);
    await assistant.send('سؤال', 'الشاشة الحالية: الرئيسية');

    expect(assistant.streaming).toBe(true);
    const emit = (event: TurnEvent['event']) => assistant.handleEvent({ turnId: 't1', event });

    emit({ type: 'textDelta', delta: 'مر' });
    emit({ type: 'textDelta', delta: 'حبا' });
    emit({
      type: 'done',
      conversationId: 'c1',
      messageId: 'm2',
      content: 'مرحبا',
      fallback: false,
      toolRounds: 0,
    });

    expect(assistant.streaming).toBe(false);
    expect(assistant.currentId).toBe('c1');
    const assistantItem = assistant.timeline.find((item) => item.kind === 'assistant');
    expect(assistantItem).toMatchObject({ kind: 'assistant', id: 'm2', content: 'مرحبا' });
    expect(assistant.timeline.find((item) => item.kind === 'user')).toMatchObject({
      pending: false,
    });
  });

  it('shows an error item when send fails before streaming starts', async () => {
    vi.spyOn(api, 'assistantSend').mockRejectedValue({ code: 'network', message: 'فشل الاتصال' });
    await assistant.send('سؤال');

    expect(assistant.streaming).toBe(false);
    expect(assistant.timeline.some((item) => item.kind === 'error')).toBe(true);
  });
});
