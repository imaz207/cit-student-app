// Global application store: account, cached portal data, sync state, theme,
// navigation and toasts. The Rust backend is the source of truth; this store
// keeps the last snapshot and mirrors live sync events.

import {
  api,
  toApiError,
  onSyncEvent,
  onAssistantEvent,
  onNavigateEvent,
  enableMockMode,
  isMockMode,
  mockModule,
} from '../api';
import {
  SECTION_KEYS,
  type AccountRecord,
  type CachedData,
  type LoginResult,
  type NavigateEvent,
  type PdfResult,
  type SectionKey,
  type SectionOutcome,
  type SyncEvent,
  type SyncReport,
  type UpdateInfo,
} from '../types';
import { assistant } from './assistant.svelte';

export type Screen =
  | 'dashboard'
  | 'timetable'
  | 'exams'
  | 'courses'
  | 'transcript'
  | 'plan'
  | 'contact'
  | 'result'
  | 'chat'
  | 'settings';

export const SCREEN_TITLES: Record<Screen, string> = {
  dashboard: 'الرئيسية',
  timetable: 'جدول المحاضرات',
  exams: 'جدول الامتحانات',
  courses: 'المقررات الدراسية',
  transcript: 'كشف الدرجات',
  plan: 'الخطة الدراسية',
  contact: 'الرسائل والتواصل',
  result: 'النتيجة',
  chat: 'المساعد الذكي',
  settings: 'الإعدادات',
};

const NAV_SCREENS = new Set<string>(Object.keys(SCREEN_TITLES));

export type Theme = 'light' | 'dark';

export interface Toast {
  id: number;
  kind: 'success' | 'error' | 'info';
  message: string;
}

export interface LiveSection {
  state: 'running' | 'done';
  outcome?: SectionOutcome;
}

export interface SectionStatusInfo {
  kind: 'fresh' | 'blocked' | 'unavailable' | 'failed' | 'running' | 'unknown';
  message: string | null;
}

export interface CourseFocus {
  key: string;
  tab: 'lectures' | 'grades' | null;
  nonce: number;
}

export interface TimetableFocus {
  day: string;
  nonce: number;
}

const THEME_KEY = 'cit.theme';
const PHOTO_KEY = 'cit.showPhoto';
const CHECK_UPDATES_KEY = 'cit.checkUpdates';
const DISMISSED_UPDATE_KEY = 'cit.dismissedUpdate';

/** Screens that have a designed PDF export. */
export const PRINTABLE_SCREENS = new Set<string>([
  'dashboard',
  'timetable',
  'exams',
  'courses',
  'transcript',
  'plan',
  'contact',
  'result',
]);

class AppStore {
  booted = $state(false);
  accountId = $state<string | null>(null);
  cached = $state<CachedData | null>(null);
  screen = $state<Screen>('dashboard');
  theme = $state<Theme>('light');
  /** Whether the profile photo is shown (remembered on this device). */
  showPhoto = $state(true);
  /** Whether the app checks GitHub for a newer release on launch. */
  checkUpdates = $state(true);
  /** Latest release info returned by the background check (if any). */
  updateInfo = $state<UpdateInfo | null>(null);
  /** Version the user dismissed the update banner for (remembered). */
  dismissedUpdate = $state<string | null>(null);

  // Floating assistant widget (bottom-left dock).
  chatOpen = $state(false);
  chatReturnScreen: Screen = 'dashboard';

  // PDF export state.
  pdfBusy = $state(false);
  pdfResult = $state<PdfResult | null>(null);

  toasts = $state<Toast[]>([]);

  // Live sync state (filled from `sync-event` events).
  live = $state<Record<string, LiveSection>>({});
  syncRunning = $state(false);
  syncError = $state<string | null>(null);
  syncErrorCode = $state<string | null>(null);

  // Login screen state.
  loginRunning = $state(false);
  loginError = $state<string | null>(null);
  savedAccounts = $state<AccountRecord[]>([]);

  // Focus requests coming from the AI `navigate` tool.
  courseFocus = $state<CourseFocus | null>(null);
  timetableFocus = $state<TimetableFocus | null>(null);

  #bound = false;
  #toastSeq = 0;

  get hasAccount(): boolean {
    return this.accountId !== null;
  }

  get account(): AccountRecord | null {
    return this.cached?.account ?? null;
  }

  get term(): string {
    return (
      this.cached?.dashboard?.profile.term ||
      this.cached?.account?.term ||
      this.cached?.timetable?.term ||
      ''
    );
  }

  get studentName(): string {
    return (
      this.cached?.dashboard?.profile.fullName ||
      this.cached?.account?.displayName ||
      ''
    );
  }

  /** The section currently being fetched, if any (during login or sync). */
  get runningSection(): string | null {
    for (const key of SECTION_KEYS) {
      if (this.live[key]?.state === 'running') return key;
    }
    return null;
  }

  get completedSections(): number {
    let n = 0;
    for (const key of SECTION_KEYS) {
      if (this.live[key]?.state === 'done') n++;
    }
    return n;
  }

  // ------------------------------------------------------------------ init

  async init(): Promise<void> {
    this.applyStoredTheme();
    this.applyStoredPhoto();
    this.applyStoredUpdatePrefs();
    if (import.meta.env.DEV) {
      const mock = await mockModule();
      if (mock.mockRequested()) {
        enableMockMode();
        const cfg = mock.mockBootConfig();
        this.theme = cfg.theme;
        this.applyTheme();
        this.showPhoto = cfg.showPhoto;
        this.applyPhotoVisibility();
        this.screen = cfg.screen;
        this.chatOpen = cfg.chatOpen;
      }
    }
    if (!this.#bound) {
      this.#bound = true;
      try {
        await onSyncEvent((ev) => this.handleSyncEvent(ev));
        await onAssistantEvent((ev) => assistant.handleEvent(ev));
        await onNavigateEvent((ev) => this.handleNavigate(ev));
      } catch (e) {
        console.error('failed to bind backend events', e);
      }
    }
    try {
      const boot = await api.bootstrap();
      this.accountId = boot.accountId;
      this.cached = boot.cached;
    } catch (e) {
      const err = toApiError(e);
      this.toast('error', err.message);
    }
    this.booted = true;
    void this.checkUpdate();
    if (this.accountId) {
      await assistant.init();
      if (isMockMode()) {
        const mock = await mockModule();
        const cfg = mock.mockBootConfig();
        if (cfg.conv) await assistant.openConversation(cfg.conv);
      } else {
        void this.syncNow();
      }
    } else {
      void this.loadSavedAccounts();
    }
  }

  // ----------------------------------------------------------------- theme

  applyStoredTheme(): void {
    let saved: string | null = null;
    try {
      saved = localStorage.getItem(THEME_KEY);
    } catch {
      saved = null;
    }
    const prefersDark =
      typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches;
    this.theme = saved === 'dark' || saved === 'light' ? saved : prefersDark ? 'dark' : 'light';
    this.applyTheme();
  }

  applyTheme(): void {
    document.documentElement.dataset.theme = this.theme;
    document.documentElement.style.colorScheme = this.theme;
  }

  setTheme(theme: Theme): void {
    this.theme = theme;
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      /* storage may be unavailable */
    }
    this.applyTheme();
  }

  toggleTheme(): void {
    this.setTheme(this.theme === 'dark' ? 'light' : 'dark');
  }

  // ------------------------------------------------------- profile photo

  applyStoredPhoto(): void {
    let saved: string | null = null;
    try {
      saved = localStorage.getItem(PHOTO_KEY);
    } catch {
      saved = null;
    }
    this.showPhoto = saved !== '0';
    this.applyPhotoVisibility();
  }

  applyPhotoVisibility(): void {
    document.documentElement.dataset.photo = this.showPhoto ? 'on' : 'off';
  }

  setShowPhoto(show: boolean): void {
    this.showPhoto = show;
    try {
      localStorage.setItem(PHOTO_KEY, show ? '1' : '0');
    } catch {
      /* storage may be unavailable */
    }
    this.applyPhotoVisibility();
  }

  // -------------------------------------------------------------- updates

  get updateAvailable(): boolean {
    const info = this.updateInfo;
    return !!info && info.available && info.latestVersion !== this.dismissedUpdate;
  }

  applyStoredUpdatePrefs(): void {
    try {
      this.checkUpdates = localStorage.getItem(CHECK_UPDATES_KEY) !== '0';
      this.dismissedUpdate = localStorage.getItem(DISMISSED_UPDATE_KEY);
    } catch {
      this.checkUpdates = true;
      this.dismissedUpdate = null;
    }
  }

  setCheckUpdates(enabled: boolean): void {
    this.checkUpdates = enabled;
    try {
      localStorage.setItem(CHECK_UPDATES_KEY, enabled ? '1' : '0');
    } catch {
      /* storage may be unavailable */
    }
    if (enabled) {
      void this.checkUpdate();
    } else {
      this.updateInfo = null;
    }
  }

  /** Anonymous check of the public GitHub releases feed (silent on failure). */
  async checkUpdate(): Promise<void> {
    if (!this.checkUpdates) return;
    try {
      const info = await api.checkUpdate();
      this.updateInfo = info.available ? info : null;
    } catch {
      /* offline / rate-limited / disabled: nothing to show */
    }
  }

  dismissUpdate(): void {
    const version = this.updateInfo?.latestVersion;
    if (!version) return;
    this.dismissedUpdate = version;
    try {
      localStorage.setItem(DISMISSED_UPDATE_KEY, version);
    } catch {
      /* storage may be unavailable */
    }
  }

  async openUpdate(): Promise<void> {
    try {
      await api.openLatestRelease();
    } catch (e) {
      this.toast('error', toApiError(e).message, 5000);
    }
  }

  // ---------------------------------------------------------------- toasts

  toast(kind: Toast['kind'], message: string, timeout = 4500): void {
    const id = ++this.#toastSeq;
    this.toasts = [...this.toasts, { id, kind, message }];
    if (timeout > 0) {
      setTimeout(() => this.dismissToast(id), timeout);
    }
  }

  dismissToast(id: number): void {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  // ------------------------------------------------------------ navigation

  go(screen: Screen): void {
    if (screen === 'chat') {
      this.expandChat();
      return;
    }
    this.screen = screen;
  }

  // ------------------------------------------------------ assistant widget

  toggleChat(): void {
    if (this.chatOpen) this.closeChat();
    else this.openChat();
  }

  openChat(): void {
    if (!this.hasAccount) return;
    this.chatOpen = true;
    void assistant.refreshConversations();
  }

  closeChat(): void {
    this.chatOpen = false;
  }

  /** Open the full-screen assistant (from the floating widget). */
  expandChat(): void {
    if (this.screen !== 'chat') this.chatReturnScreen = this.screen;
    this.chatOpen = false;
    this.screen = 'chat';
    void assistant.refreshConversations();
  }

  /** Return from the full-screen assistant to the previous screen and reopen the widget. */
  collapseChat(): void {
    this.screen = this.chatReturnScreen === 'chat' ? 'dashboard' : this.chatReturnScreen;
    this.chatOpen = true;
    void assistant.refreshConversations();
  }

  // ------------------------------------------------------------------ PDF

  /** Export the current screen as a branded PDF file. */
  async exportPdf(): Promise<void> {
    const section = this.screen;
    if (this.pdfBusy || !PRINTABLE_SCREENS.has(section)) return;
    this.pdfBusy = true;
    try {
      const res = await api.exportPdf(section, this.theme);
      this.pdfResult = res;
    } catch (e) {
      this.toast('error', toApiError(e).message, 6500);
    } finally {
      this.pdfBusy = false;
    }
  }

  async openPdfResult(): Promise<void> {
    const res = this.pdfResult;
    if (!res) return;
    try {
      await api.openExportedFile(res.path);
      this.pdfResult = null;
    } catch (e) {
      this.toast('error', toApiError(e).message, 6000);
    }
  }

  handleNavigate(ev: NavigateEvent): void {
    const screen = ev.screen;
    if (!NAV_SCREENS.has(screen)) return;
    const params = ev.params ?? {};
    const nonce = Date.now();
    if (screen === 'chat') {
      this.openChat();
      return;
    }
    if (screen === 'courses') {
      const key = typeof params.course === 'string' ? params.course : '';
      const tabRaw = typeof params.tab === 'string' ? params.tab : '';
      const tab = tabRaw === 'grades' ? 'grades' : tabRaw === 'lectures' ? 'lectures' : null;
      this.courseFocus = { key, tab, nonce };
    } else if (screen === 'timetable') {
      const day = typeof params.day === 'string' ? params.day : '';
      this.timetableFocus = { day, nonce };
    }
    this.screen = screen as Screen;
  }

  // ------------------------------------------------------------------ sync

  async refreshCached(): Promise<void> {
    if (!this.accountId) return;
    try {
      this.cached = await api.getCached();
    } catch {
      /* keep the previous snapshot */
    }
  }

  handleSyncEvent(ev: SyncEvent): void {
    switch (ev.type) {
      case 'sectionStarted': {
        this.syncRunning = true;
        this.live = { ...this.live, [ev.section]: { state: 'running' } };
        break;
      }
      case 'sectionFinished': {
        this.live = {
          ...this.live,
          [ev.section]: { state: 'done', outcome: ev.outcome },
        };
        break;
      }
      case 'reauthenticated': {
        this.toast('info', 'انتهت الجلسة، وأُعيد تسجيل الدخول تلقائياً.', 3500);
        break;
      }
      case 'finished': {
        this.#applyReport(ev.report, false);
        break;
      }
    }
  }

  #applyReport(report: SyncReport, manual: boolean): void {
    this.syncRunning = false;
    if (report.error) {
      this.syncError = report.error.message;
      this.syncErrorCode = report.error.code;
      if (manual || report.error.code === 'invalid_credentials') {
        this.toast('error', report.error.message, 6000);
      }
    } else {
      this.syncError = null;
      this.syncErrorCode = null;
      if (manual) {
        const failed = report.results.filter((r) => r.outcome.kind === 'failed').length;
        if (failed > 0) {
          this.toast('info', `تم تحديث البيانات، لكن تعذّر جلب ${failed} من الأقسام. البيانات السابقة محفوظة.`, 5500);
        } else {
          this.toast('success', 'تم تحديث البيانات من المنظومة.');
        }
      }
    }
    void this.refreshCached();
  }

  /** Sync the last used account (manual button or background startup refresh). */
  async syncNow(opts: { manual?: boolean } = {}): Promise<void> {
    if (this.syncRunning || !this.accountId) return;
    const manual = opts.manual === true;
    this.syncRunning = true;
    this.live = {};
    try {
      const report = await api.syncNow();
      if (report) {
        this.#applyReport(report, manual);
      } else {
        this.syncRunning = false;
      }
    } catch (e) {
      const err = toApiError(e);
      this.syncRunning = false;
      this.syncError = err.message;
      this.syncErrorCode = err.code;
      if (manual) this.toast('error', err.message, 6000);
    } finally {
      await this.refreshCached();
    }
  }

  sectionStatus(section: SectionKey | string): SectionStatusInfo {
    const l = this.live[section];
    if (l?.state === 'running') return { kind: 'running', message: null };
    if (l?.state === 'done' && l.outcome) {
      const o = l.outcome;
      if (o.kind === 'fresh') return { kind: 'fresh', message: null };
      return { kind: o.kind, message: o.message };
    }
    const rec = this.cached?.statuses.find((s) => s.section === section);
    if (rec) return { kind: rec.status, message: rec.message ?? null };
    return { kind: 'unknown', message: null };
  }

  /** Human message for a section without data (status reason or fallback). */
  sectionMessage(section: SectionKey | string, fallback: string): string {
    const s = this.sectionStatus(section);
    if ((s.kind === 'blocked' || s.kind === 'unavailable' || s.kind === 'failed') && s.message) {
      return s.message;
    }
    return fallback;
  }

  // --------------------------------------------------------------- account

  async loadSavedAccounts(): Promise<void> {
    try {
      this.savedAccounts = await api.listAccounts();
    } catch {
      this.savedAccounts = [];
    }
  }

  #beginLogin(): void {
    this.loginRunning = true;
    this.loginError = null;
    this.live = {};
    this.syncRunning = true;
    this.syncError = null;
    this.syncErrorCode = null;
  }

  async #completeLogin(res: LoginResult): Promise<void> {
    this.accountId = res.report.accountId;
    this.cached = res.cached;
    this.screen = 'dashboard';
    this.chatOpen = false;
    this.syncRunning = false;
    this.loginRunning = false;
    if (res.report.error) {
      this.syncError = res.report.error.message;
      this.syncErrorCode = res.report.error.code;
      this.toast('error', res.report.error.message, 6000);
    } else {
      const failed = res.report.results.filter((r) => r.outcome.kind === 'failed').length;
      if (failed > 0) {
        this.toast('success', 'تم تسجيل الدخول وجلب البيانات.');
        this.toast('info', `تعذّر جلب ${failed} من الأقسام؛ يمكنك تحديثها لاحقاً.`, 5500);
      } else {
        this.toast('success', `أهلاً ${this.studentName || ''} — تم جلب بياناتك بنجاح.`.trim());
      }
    }
    await assistant.init();
  }

  #loginFailed(e: unknown, saved: boolean): void {
    const err = toApiError(e);
    if (err.code === 'invalid_credentials') {
      this.loginError = saved
        ? 'تعذّر تسجيل الدخول بهذا الحساب. قد تكون كلمة المرور المحفوظة تغيّرت — احذف الحساب من القائمة ثم سجّل الدخول من جديد.'
        : 'رقم القيد أو كلمة المرور غير صحيحة. تأكد من البيانات وحاول مرة أخرى.';
    } else {
      this.loginError = err.message;
    }
  }

  async login(studentId: string, password: string): Promise<boolean> {
    if (this.loginRunning) return false;
    this.#beginLogin();
    try {
      const res = await api.login(studentId.trim(), password);
      await this.#completeLogin(res);
      return true;
    } catch (e) {
      this.#loginFailed(e, false);
      return false;
    } finally {
      this.loginRunning = false;
      this.syncRunning = false;
      this.live = {};
    }
  }

  /** One-click login to an account saved on this device. */
  async loginSaved(accountId: string): Promise<boolean> {
    if (this.loginRunning) return false;
    this.#beginLogin();
    try {
      const res = await api.loginSaved(accountId);
      await this.#completeLogin(res);
      return true;
    } catch (e) {
      this.#loginFailed(e, true);
      return false;
    } finally {
      this.loginRunning = false;
      this.syncRunning = false;
      this.live = {};
    }
  }

  #resetLocal(): void {
    this.accountId = null;
    this.cached = null;
    this.live = {};
    this.syncRunning = false;
    this.syncError = null;
    this.syncErrorCode = null;
    this.loginError = null;
    this.courseFocus = null;
    this.timetableFocus = null;
    this.screen = 'dashboard';
    this.chatOpen = false;
    this.chatReturnScreen = 'dashboard';
    assistant.reset();
  }

  async logout(): Promise<void> {
    try {
      await api.logout();
    } catch (e) {
      const err = toApiError(e);
      this.toast('error', err.message);
      return;
    }
    this.#resetLocal();
    void this.loadSavedAccounts();
  }

  async forgetAccount(accountId: string): Promise<boolean> {
    try {
      await api.forgetAccount(accountId);
    } catch (e) {
      const err = toApiError(e);
      this.toast('error', err.message);
      return false;
    }
    if (accountId === this.accountId) {
      this.#resetLocal();
    }
    this.savedAccounts = this.savedAccounts.filter((a) => a.accountId !== accountId);
    this.toast('success', 'تم حذف الحساب وبياناته من هذا الجهاز.');
    return true;
  }

  /** Load the assistant panel and conversations after login/startup. */
  async reloadAssistant(): Promise<void> {
    await assistant.init();
  }
}

export const app = new AppStore();
