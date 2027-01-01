// Typed wrappers around Tauri commands and events.
//
// In development only, a `?mock=1` query parameter switches every call to the
// in-memory mock backend (`mock.ts`) so the UI can be rendered and inspected
// in a normal browser without touching the user's data or opening a window.

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AbsenceReport,
  AccountRecord,
  AiSettings,
  AnnouncementCache,
  AnnouncementSyncResult,
  AssistantStateInfo,
  BootstrapInfo,
  CachedData,
  CalendarExportResult,
  ExportTicket,
  ChatMessage,
  ConnectionCheck,
  Conversation,
  GpaOverview,
  GpaSelection,
  GpaSimulation,
  LoginResult,
  NavigateEvent,
  PdfResult,
  ReminderPermissionResult,
  RemindersSettings,
  RuntimeInfo,
  SecurityStatus,
  StudySettings,
  SyncEvent,
  SyncReport,
  TodayBriefing,
  TurnEvent,
  UpdateInfo,
} from './types';

export class ApiError extends Error {
  code: string;
  /** Suggested wait in seconds for throttled errors (e.g. PIN attempts). */
  retryAfterSecs?: number;
  constructor(code: string, message: string, retryAfterSecs?: number) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
    this.retryAfterSecs = retryAfterSecs;
  }
}

export function toApiError(e: unknown): ApiError {
  if (e instanceof ApiError) return e;
  if (e && typeof e === 'object' && 'message' in e) {
    const obj = e as { code?: unknown; message?: unknown; retryAfterSecs?: unknown };
    const retryAfterSecs =
      typeof obj.retryAfterSecs === 'number' &&
      Number.isFinite(obj.retryAfterSecs) &&
      obj.retryAfterSecs > 0
        ? obj.retryAfterSecs
        : undefined;
    return new ApiError(
      typeof obj.code === 'string' ? obj.code : 'error',
      typeof obj.message === 'string' ? obj.message : 'حدث خطأ غير متوقع.',
      retryAfterSecs,
    );
  }
  if (typeof e === 'string') return new ApiError('error', e);
  return new ApiError('error', 'حدث خطأ غير متوقع.');
}

let mockEnabled = false;

/** Enable the development-only in-memory backend. */
export function enableMockMode(): void {
  mockEnabled = true;
}

export function isMockMode(): boolean {
  return mockEnabled;
}

/**
 * Load the development-only mock backend. The specifier is intentionally
 * hidden from the bundler so it is never emitted into production builds; the
 * returned type still comes from the real module.
 */
export async function mockModule(): Promise<typeof import('./mock')> {
  const spec = './mock.ts';
  return (await import(/* @vite-ignore */ spec)) as typeof import('./mock');
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (import.meta.env.DEV && mockEnabled) {
    const mock = await mockModule();
    return mock.mockInvoke<T>(cmd, args ?? {});
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toApiError(e);
  }
}

function subscribe<T>(event: string, cb: (ev: T) => void): Promise<UnlistenFn> {
  if (import.meta.env.DEV && mockEnabled) return Promise.resolve(() => {});
  return listen<T>(event, (e) => cb(e.payload));
}

export const api = {
  // ---------------------------------------------------------------- account
  bootstrap: () => call<BootstrapInfo>('bootstrap'),
  getCached: () => call<CachedData>('get_cached'),
  login: (studentId: string, password: string) =>
    call<LoginResult>('login', { studentId, password }),
  loginSaved: (accountId: string) => call<LoginResult>('login_saved', { accountId }),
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
  assistantSend: (conversationId: string | null, text: string, screenContext?: string | null) =>
    call<void>('assistant_send', {
      conversationId,
      text,
      screenContext: screenContext && screenContext.trim() ? screenContext.trim() : null,
    }),
  assistantCancel: () => call<void>('assistant_cancel'),

  // ----------------------------------------------------------- announcements
  announcementsCached: () => call<AnnouncementCache>('announcements_cached'),
  announcementsSync: () => call<AnnouncementSyncResult>('announcements_sync'),
  announcementsOpen: (id: number) => call<void>('announcements_open', { id }),

  // ------------------------------------------------------------------ study
  studySettingsGet: () => call<StudySettings>('study_settings_get'),
  studySettingsSet: (settings: StudySettings) =>
    call<StudySettings>('study_settings_set', { settings }),
  absenceReport: () => call<AbsenceReport>('absence_report'),
  todayBriefing: () => call<TodayBriefing>('today_briefing'),
  gpaOverview: () => call<GpaOverview>('gpa_overview'),
  gpaSimulate: (selections: GpaSelection[]) =>
    call<GpaSimulation>('gpa_simulate', { selections }),
  calendarExport: (kind: 'timetable' | 'exams') =>
    call<CalendarExportResult>('calendar_export', { kind }),

  // -------------------------------------------------------------- reminders
  remindersSettingsGet: () => call<RemindersSettings>('reminders_settings_get'),
  remindersSettingsSet: (settings: RemindersSettings) =>
    call<RemindersSettings>('reminders_settings_set', { settings }),
  reminderTest: () => call<void>('reminder_test'),

  // --------------------------------------------------------------- security
  securityStatus: () => call<SecurityStatus>('security_status'),
  securitySetPin: (pin: string, currentPin?: string | null) =>
    call<SecurityStatus>('security_set_pin', {
      pin,
      currentPin: currentPin ? currentPin : null,
    }),
  securityClearPin: (pin: string) =>
    call<SecurityStatus>('security_clear_pin', { pin }),
  securityVerifyPin: (pin: string) =>
    call<SecurityStatus>('security_verify_pin', { pin }),
  securityLock: () => call<SecurityStatus>('security_lock'),

  // -------------------------------------------------------------------- pdf
  exportPdf: (section: string, theme: 'light' | 'dark') =>
    call<PdfResult>('export_pdf', { section, theme }),
  beginExportPdf: (section: string, theme: 'light' | 'dark') =>
    call<ExportTicket>('begin_export_pdf', { section, theme }),
  printReady: (token: string) => call<PdfResult | null>('print_ready', { token }),
  openExportedFile: (path: string) => call<void>('open_exported_file', { path }),
  shareExportedFile: (path: string) => call<void>('share_exported_file', { path }),

  // ----------------------------------------------------------------- update
  checkUpdate: () => call<UpdateInfo>('check_update'),
  openLatestRelease: () => call<void>('open_latest_release'),
  openFeedback: () => call<void>('open_feedback'),

  // ---------------------------------------------------------------- runtime
  runtimeInfo: () => call<RuntimeInfo>('runtime_info'),
  androidRequestReminderPermissions: () =>
    call<ReminderPermissionResult>('android_request_reminder_permissions'),
  androidExitApp: () => call<void>('android_exit_app'),
};

export function onSyncEvent(cb: (ev: SyncEvent) => void): Promise<UnlistenFn> {
  return subscribe<SyncEvent>('sync-event', cb);
}

export function onAssistantEvent(cb: (ev: TurnEvent) => void): Promise<UnlistenFn> {
  return subscribe<TurnEvent>('assistant-event', cb);
}

export function onNavigateEvent(cb: (ev: NavigateEvent) => void): Promise<UnlistenFn> {
  return subscribe<NavigateEvent>('navigate', cb);
}

export function onAppLock(cb: () => void): Promise<UnlistenFn> {
  return subscribe<boolean>('app-lock', () => cb());
}

export function onAndroidBack(cb: () => void): Promise<UnlistenFn> {
  return subscribe<boolean>('android-back', () => cb());
}
