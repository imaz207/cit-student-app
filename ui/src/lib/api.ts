// Typed wrappers around Tauri commands and events.

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AccountRecord,
  AiSettings,
  AssistantStateInfo,
  BootstrapInfo,
  CachedData,
  ChatMessage,
  ConnectionCheck,
  Conversation,
  LoginResult,
  NavigateEvent,
  SyncEvent,
  SyncReport,
  TurnEvent,
} from './types';

export class ApiError extends Error {
  code: string;
  constructor(code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
  }
}

export function toApiError(e: unknown): ApiError {
  if (e instanceof ApiError) return e;
  if (e && typeof e === 'object' && 'message' in e) {
    const obj = e as { code?: unknown; message?: unknown };
    return new ApiError(
      typeof obj.code === 'string' ? obj.code : 'error',
      typeof obj.message === 'string' ? obj.message : 'حدث خطأ غير متوقع.',
    );
  }
  if (typeof e === 'string') return new ApiError('error', e);
  return new ApiError('error', 'حدث خطأ غير متوقع.');
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toApiError(e);
  }
}

export const api = {
  // ---------------------------------------------------------------- account
  bootstrap: () => call<BootstrapInfo>('bootstrap'),
  getCached: () => call<CachedData>('get_cached'),
  login: (studentId: string, password: string) =>
    call<LoginResult>('login', { studentId, password }),
  syncNow: () => call<SyncReport | null>('sync_now'),
  logout: () => call<void>('logout'),
  listAccounts: () => call<AccountRecord[]>('list_accounts'),
  forgetAccount: (accountId: string) => call<void>('forget_account', { accountId }),

  // -------------------------------------------------------------- assistant
  assistantState: () => call<AssistantStateInfo>('assistant_state'),
  assistantSaveSettings: (settings: AiSettings) =>
    call<AiSettings>('assistant_save_settings', { settings }),
  assistantSaveApiKey: (providerId: string, apiKey: string) =>
    call<boolean>('assistant_save_api_key', { providerId, apiKey }),
  assistantDeleteApiKey: (providerId: string) =>
    call<boolean>('assistant_delete_api_key', { providerId }),
  assistantHasApiKey: (providerId: string) =>
    call<boolean>('assistant_has_api_key', { providerId }),
  assistantTestConnection: (settings: AiSettings, apiKey?: string | null) =>
    call<ConnectionCheck>('assistant_test_connection', {
      settings,
      apiKey: apiKey && apiKey.trim() ? apiKey : null,
    }),
  assistantListModels: (settings: AiSettings, apiKey?: string | null) =>
    call<string[]>('assistant_list_models', {
      settings,
      apiKey: apiKey && apiKey.trim() ? apiKey : null,
    }),
  assistantListConversations: () => call<Conversation[]>('assistant_list_conversations'),
  assistantMessages: (conversationId: string) =>
    call<ChatMessage[]>('assistant_conversation_messages', { conversationId }),
  assistantRenameConversation: (conversationId: string, title: string) =>
    call<void>('assistant_rename_conversation', { conversationId, title }),
  assistantDeleteConversation: (conversationId: string) =>
    call<void>('assistant_delete_conversation', { conversationId }),
  assistantActiveTurn: () => call<string | null>('assistant_active_turn'),
  assistantSend: (conversationId: string | null, text: string) =>
    call<void>('assistant_send', { conversationId, text }),
  assistantCancel: () => call<void>('assistant_cancel'),
};

export function onSyncEvent(cb: (ev: SyncEvent) => void): Promise<UnlistenFn> {
  return listen<SyncEvent>('sync-event', (e) => cb(e.payload));
}

export function onAssistantEvent(cb: (ev: TurnEvent) => void): Promise<UnlistenFn> {
  return listen<TurnEvent>('assistant-event', (e) => cb(e.payload));
}

export function onNavigateEvent(cb: (ev: NavigateEvent) => void): Promise<UnlistenFn> {
  return listen<NavigateEvent>('navigate', (e) => cb(e.payload));
}
