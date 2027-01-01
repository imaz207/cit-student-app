// Reactive store for the AI assistant: settings summary, conversations,
// timeline of the open conversation and live streaming state.

import { api, toApiError } from '../api';
import { TOOL_LABELS } from '../format';
import type {
  AiSettings,
  ChatMessage,
  Conversation,
  ProviderPreset,
  TurnEvent,
} from '../types';

export interface UserItem {
  kind: 'user';
  id: string;
  content: string;
  pending?: boolean;
}

export interface AssistantItem {
  kind: 'assistant';
  id: string;
  content: string;
  streaming?: boolean;
  cancelled?: boolean;
  fallback?: boolean;
}

export interface ToolItem {
  kind: 'tool';
  id: string;
  name: string;
  label: string;
  status: 'running' | 'done' | 'error';
  summary: string;
}

export interface ErrorItem {
  kind: 'error';
  id: string;
  message: string;
  code?: string;
}

export type TimelineItem = UserItem | AssistantItem | ToolItem | ErrorItem;

export function defaultAiSettings(): AiSettings {
  return {
    providerId: '',
    baseUrl: '',
    model: '',
    toolMode: 'auto',
    includeContact: false,
    redactPersonal: true,
    customInstructions: '',
    models: [],
    supportsTools: null,
  };
}

function parseMeta(raw: string | null | undefined): Record<string, unknown> | null {
  if (!raw) return null;
  try {
    const value: unknown = JSON.parse(raw);
    return value && typeof value === 'object' ? (value as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

/** Convert stored chat rows into UI timeline items. */
export function messagesToTimeline(rows: ChatMessage[]): TimelineItem[] {
  const items: TimelineItem[] = [];
  const pendingCalls = new Map<string, { name: string; label: string; index: number }>();

  for (const row of rows) {
    const meta = parseMeta(row.metaJson);
    if (row.role === 'user') {
      items.push({ kind: 'user', id: row.id, content: row.content });
    } else if (row.role === 'assistant') {
      const text = row.content ?? '';
      if (text.trim().length > 0) {
        items.push({
          kind: 'assistant',
          id: row.id,
          content: text,
          cancelled: meta?.cancelled === true,
          fallback: meta?.fallback === true,
        });
      }
      const calls = meta?.toolCalls;
      if (Array.isArray(calls)) {
        for (const call of calls) {
          if (!call || typeof call !== 'object') continue;
          const c = call as Record<string, unknown>;
          if (typeof c.id !== 'string') continue;
          const name = typeof c.name === 'string' ? c.name : 'tool';
          const label = TOOL_LABELS[name] ?? name;
          items.push({
            kind: 'tool',
            id: `call-${c.id}`,
            name,
            label,
            status: 'running',
            summary: '',
          });
          pendingCalls.set(c.id, { name, label, index: items.length - 1 });
        }
      }
    } else if (row.role === 'tool') {
      const callId = row.toolCallId ?? '';
      const metaOk = meta?.ok !== false;
      const summary = typeof meta?.summary === 'string' ? meta.summary : '';
      const pending = pendingCalls.get(callId);
      if (pending) {
        const item = items[pending.index];
        if (item && item.kind === 'tool') {
          item.id = row.id;
          item.status = metaOk ? 'done' : 'error';
          item.summary = summary;
        }
        pendingCalls.delete(callId);
      } else {
        const name = row.name ?? 'tool';
        items.push({
          kind: 'tool',
          id: row.id,
          name,
          label: TOOL_LABELS[name] ?? name,
          status: metaOk ? 'done' : 'error',
          summary,
        });
      }
    }
  }

  // Tool calls that never received a result (e.g. cancelled mid-tool).
  for (const pending of pendingCalls.values()) {
    const item = items[pending.index];
    if (item && item.kind === 'tool') {
      item.status = 'error';
      item.summary = 'لم تُنفَّذ الأداة';
    }
  }
  return items;
}

class AssistantStore {
  settings = $state<AiSettings>(defaultAiSettings());
  hasApiKey = $state(false);
  presets = $state<ProviderPreset[]>([]);
  loaded = $state(false);
  settingsLoaded = $state(false);
  /** JSON snapshot of the last settings saved on the backend (for dirty checks). */
  savedJson = $state('');
  /** Provider id that `hasApiKey` refers to. */
  savedProviderId = $state('');

  conversations = $state<Conversation[]>([]);
  currentId = $state<string | null>(null);
  timeline = $state<TimelineItem[]>([]);
  loadingMessages = $state(false);

  streaming = $state(false);
  stopping = $state(false);

  #seq = 0;
  #liveSeq = 0;
  #generation = 0;
  #initSeq = 0;
  #convSeq = 0;
  #openSeq = 0;

  get configured(): boolean {
    return (
      this.settings.providerId.trim().length > 0 &&
      this.hasApiKey &&
      this.settings.baseUrl.trim().length > 0 &&
      this.settings.model.trim().length > 0
    );
  }

  get currentConversation(): Conversation | null {
    if (!this.currentId) return null;
    return this.conversations.find((c) => c.id === this.currentId) ?? null;
  }

  async init(): Promise<void> {
    const gen = this.#generation;
    const initSeq = ++this.#initSeq;
    this.loaded = false;
    try {
      await this.refreshState();
      if (gen !== this.#generation || initSeq !== this.#initSeq) return;
      await this.refreshConversations();
    } catch (e) {
      if (gen === this.#generation) console.error('assistant init failed', e);
    }
    if (gen !== this.#generation || initSeq !== this.#initSeq) return;
    this.loaded = true;
  }

  reset(): void {
    this.#generation++;
    this.#initSeq++;
    this.#convSeq++;
    this.#openSeq++;
    this.settings = defaultAiSettings();
    this.hasApiKey = false;
    this.presets = [];
    this.loaded = false;
    this.settingsLoaded = false;
    this.savedJson = '';
    this.savedProviderId = '';
    this.conversations = [];
    this.currentId = null;
    this.timeline = [];
    this.loadingMessages = false;
    this.streaming = false;
    this.stopping = false;
  }

  async refreshState(): Promise<void> {
    const gen = this.#generation;
    const info = await api.assistantState();
    if (gen !== this.#generation) return;
    this.settings = info.settings;
    this.hasApiKey = info.hasApiKey;
    this.presets = info.presets;
    this.settingsLoaded = true;
    this.savedProviderId = info.settings.providerId;
    this.savedJson = JSON.stringify($state.snapshot(this.settings));
  }

  async refreshConversations(): Promise<void> {
    const gen = this.#generation;
    const seq = ++this.#convSeq;
    try {
      const list = await api.assistantListConversations();
      if (gen !== this.#generation || seq !== this.#convSeq) return;
      this.conversations = list;
    } catch (e) {
      if (gen === this.#generation && seq === this.#convSeq) {
        console.error('list conversations failed', e);
      }
    }
  }

  async openConversation(id: string): Promise<void> {
    if (this.streaming) return;
    const gen = this.#generation;
    const seq = ++this.#openSeq;
    this.currentId = id;
    this.loadingMessages = true;
    try {
      const rows = await api.assistantMessages(id);
      if (gen !== this.#generation || seq !== this.#openSeq || this.currentId !== id) return;
      this.timeline = messagesToTimeline(rows);
    } catch (e) {
      if (gen !== this.#generation || seq !== this.#openSeq || this.currentId !== id) return;
      const err = toApiError(e);
      this.timeline = [
        { kind: 'error', id: `err-${Date.now()}`, code: err.code, message: err.message },
      ];
    } finally {
      if (seq === this.#openSeq) this.loadingMessages = false;
    }
  }

  newConversation(): void {
    if (this.streaming) return;
    this.#openSeq++;
    this.loadingMessages = false;
    this.currentId = null;
    this.timeline = [];
  }

  async send(text: string, screenContext?: string): Promise<void> {
    const content = text.trim();
    if (!content || this.streaming || this.loadingMessages) return;

    const userId = `local-user-${++this.#seq}`;
    this.timeline.push({ kind: 'user', id: userId, content, pending: true });
    this.timeline.push({
      kind: 'assistant',
      id: `live-${++this.#liveSeq}`,
      content: '',
      streaming: true,
    });
    this.streaming = true;
    this.stopping = false;

    try {
      await api.assistantSend(this.currentId, content, screenContext);
    } catch (e) {
      const err = toApiError(e);
      const idx = this.#lastIndex();
      if (idx >= 0) {
        const last = this.timeline[idx];
        if (last.kind === 'assistant' && last.streaming && !last.content) {
          this.timeline.splice(idx, 1);
        }
      }
      for (const item of this.timeline) {
        if (item.kind === 'user' && item.pending) item.pending = false;
      }
      this.timeline.push({
        kind: 'error',
        id: `err-${Date.now()}`,
        code: err.code,
        message: err.message,
      });
      this.streaming = false;
      this.stopping = false;
    }
  }

  async cancel(): Promise<void> {
    if (!this.streaming) return;
    this.stopping = true;
    try {
      await api.assistantCancel();
    } catch {
      this.stopping = false;
    }
  }

  async renameConversation(id: string, title: string): Promise<void> {
    const clean = title.trim();
    if (!clean) return;
    const gen = this.#generation;
    await api.assistantRenameConversation(id, clean);
    if (gen !== this.#generation) return;
    const conv = this.conversations.find((c) => c.id === id);
    if (conv) conv.title = clean;
  }

  async deleteConversation(id: string): Promise<void> {
    if (this.streaming && this.currentId === id) return;
    const gen = this.#generation;
    await api.assistantDeleteConversation(id);
    if (gen !== this.#generation) return;
    this.conversations = this.conversations.filter((c) => c.id !== id);
    if (this.currentId === id) {
      this.#openSeq++;
      this.loadingMessages = false;
      this.currentId = null;
      this.timeline = [];
    }
  }

  #lastIndex(): number {
    return this.timeline.length - 1;
  }

  /** Apply a streamed assistant event (called from the Tauri event listener). */
  handleEvent(ev: TurnEvent): void {
    if (!this.streaming) return;
    const e = ev.event;
    switch (e.type) {
      case 'conversationCreated': {
        this.currentId = e.conversationId;
        void this.refreshConversations();
        break;
      }
      case 'textDelta': {
        const idx = this.#lastIndex();
        let last = idx >= 0 ? this.timeline[idx] : undefined;
        if (!last || last.kind !== 'assistant' || !last.streaming) {
          this.timeline.push({
            kind: 'assistant',
            id: `live-${++this.#liveSeq}`,
            content: '',
            streaming: true,
          });
          last = this.timeline[this.#lastIndex()];
        }
        if (last && last.kind === 'assistant') {
          last.content += e.delta;
        }
        break;
      }
      case 'toolCallStarted': {
        const idx = this.#lastIndex();
        if (idx >= 0) {
          const last = this.timeline[idx];
          if (last.kind === 'assistant' && last.streaming) {
            if (!last.content.trim()) this.timeline.splice(idx, 1);
            else last.streaming = false;
          }
        }
        this.timeline.push({
          kind: 'tool',
          id: e.id,
          name: e.name,
          label: e.label || TOOL_LABELS[e.name] || e.name,
          status: 'running',
          summary: '',
        });
        break;
      }
      case 'toolCallFinished': {
        for (const item of this.timeline) {
          if (item.kind === 'tool' && item.id === e.id) {
            item.status = e.ok ? 'done' : 'error';
            item.summary = e.summary;
            break;
          }
        }
        break;
      }
      case 'done': {
        this.currentId = e.conversationId;
        const idx = this.#lastIndex();
        const last = idx >= 0 ? this.timeline[idx] : undefined;
        if (last && last.kind === 'assistant' && last.streaming) {
          last.content = e.content;
          last.streaming = false;
          last.id = e.messageId;
          last.fallback = e.fallback;
        } else if (e.content.trim().length > 0) {
          this.timeline.push({
            kind: 'assistant',
            id: e.messageId,
            content: e.content,
            fallback: e.fallback,
          });
        }
        this.#finishTurn();
        break;
      }
      case 'cancelled': {
        if (e.conversationId) this.currentId = e.conversationId;
        const idx = this.#lastIndex();
        if (idx >= 0) {
          const last = this.timeline[idx];
          if (last.kind === 'assistant' && last.streaming) {
            const partial = e.partial || last.content;
            if (partial.trim()) {
              last.content = partial;
              last.streaming = false;
              last.cancelled = true;
              if (e.messageId) last.id = e.messageId;
            } else {
              this.timeline.splice(idx, 1);
            }
          }
        }
        this.#finishTurn();
        break;
      }
      case 'error': {
        const idx = this.#lastIndex();
        if (idx >= 0) {
          const last = this.timeline[idx];
          if (last.kind === 'assistant' && last.streaming) {
            if (!last.content.trim()) this.timeline.splice(idx, 1);
            else last.streaming = false;
          }
        }
        this.timeline.push({
          kind: 'error',
          id: `err-${Date.now()}`,
          code: e.code,
          message: e.message,
        });
        this.#finishTurn();
        break;
      }
    }
  }

  #finishTurn(): void {
    for (const item of this.timeline) {
      if (item.kind === 'user' && item.pending) item.pending = false;
    }
    this.streaming = false;
    this.stopping = false;
    void this.refreshConversations();
  }
}

export const assistant = new AssistantStore();
