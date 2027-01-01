// Global application store: account, cached portal data, sync state, theme,
// navigation and toasts. The Rust backend is the source of truth; this store
// keeps the last snapshot and mirrors live sync events.

import {
  api,
  toApiError,
  onSyncEvent,
  onAssistantEvent,
  onNavigateEvent,
  onAppLock,
  onAndroidBack,
  enableMockMode,
  isMockMode,
  mockModule,
} from '../api';
import {
  SECTION_KEYS,
  type AbsenceReport,
  type AccountRecord,
  type CachedData,
  type GpaOverview,
  type LoginResult,
  type NavigateEvent,
  type SectionKey,
  type SectionOutcome,
  type StudySettings,
  type SyncEvent,
  type SyncReport,
  type TodayBriefing,
} from '../types';
import { assistant } from './assistant.svelte';
import {
  PreferencesStore,
  UI_SCALE_OPTIONS,
  uiScaleValue,
  type Theme,
  type UiScale,
} from './preferences.svelte';
import { AnnouncementsStore } from './announcements.svelte';
import { ExportStore, PRINTABLE_SCREENS } from './export.svelte';

export { UI_SCALE_OPTIONS, uiScaleValue, PRINTABLE_SCREENS };
export type { Theme, UiScale };

export interface VerifyPinResult {
  ok: boolean;
  throttled: boolean;
  retryAfterSecs?: number;
  message: string;
}

export type Screen =
  | 'dashboard'
  | 'timetable'
  | 'exams'
  | 'courses'
  | 'transcript'
  | 'plan'
  | 'contact'
  | 'result'
  | 'announcements'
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
  announcements: 'إعلانات الكلية',
  chat: 'المساعد الذكي',
  settings: 'الإعدادات',
};

const NAV_SCREENS = new Set<string>(Object.keys(SCREEN_TITLES));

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

class AppStore {
  booted = $state(false);
  accountId = $state<string | null>(null);
  cached = $state<CachedData | null>(null);
  screen = $state<Screen>('dashboard');

  #prefs = new PreferencesStore((message) => this.toast('error', message, 5000));
  #announcements = new AnnouncementsStore(
    () => this.locked,
    (kind, message, timeout) => this.toast(kind, message, timeout),
  );
  #exports = new ExportStore({
    getScreen: () => this.screen,
    isLocked: () => this.locked,
    isAndroid: () => this.isAndroid,
    getTheme: () => this.theme,
    onError: (message, timeout) => this.toast('error', message, timeout),
  });

  get theme(): Theme {
    return this.#prefs.theme;
  }
  set theme(value: Theme) {
    this.#prefs.theme = value;
  }

  /** UI scale / font-size preference (remembered on this device). */
  get uiScale(): UiScale {
    return this.#prefs.uiScale;
  }
  set uiScale(value: UiScale) {
    this.#prefs.uiScale = value;
  }

  /** Whether the profile photo is shown (remembered on this device). */
  get showPhoto(): boolean {
    return this.#prefs.showPhoto;
  }
  set showPhoto(value: boolean) {
    this.#prefs.showPhoto = value;
  }

  /** Whether the app checks GitHub for a newer release on launch. */
  get checkUpdates(): boolean {
    return this.#prefs.checkUpdates;
  }
  set checkUpdates(value: boolean) {
    this.#prefs.checkUpdates = value;
  }

  /** Latest release info returned by the background check (if any). */
  get updateInfo() {
    return this.#prefs.updateInfo;
  }
  set updateInfo(value) {
    this.#prefs.updateInfo = value;
  }

  /** Version the user dismissed the update banner for (remembered). */
  get dismissedUpdate(): string | null {
    return this.#prefs.dismissedUpdate;
  }
  set dismissedUpdate(value: string | null) {
    this.#prefs.dismissedUpdate = value;
  }

  // Floating assistant widget (bottom-left dock).
  chatOpen = $state(false);
  chatReturnScreen: Screen = 'dashboard';

  // Runtime platform (set from Rust at startup).
  platform = $state<'windows' | 'android'>('windows');
  viewportWidth = $state(typeof window !== 'undefined' ? window.innerWidth : 1280);
  /** Mobile "more" sheet (4+More bottom navigation). */
  mobileMoreOpen = $state(false);

  // PDF export state.
  get pdfBusy(): boolean {
    return this.#exports.pdfBusy;
  }
  set pdfBusy(value: boolean) {
    this.#exports.pdfBusy = value;
  }
  get pdfResult() {
    return this.#exports.pdfResult;
  }
  set pdfResult(value) {
    this.#exports.pdfResult = value;
  }
  /** Android in-app print document currently being rendered. */
  get printRequest() {
    return this.#exports.printRequest;
  }
  set printRequest(value) {
    this.#exports.printRequest = value;
  }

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
  /** Request to open a specific announcement (from quick search / assistant). */
  announcementFocus = $state<{ id: number; nonce: number } | null>(null);

  // Optional PIN lock (device-level, stored hashed in Windows Credential Manager).
  locked = $state(false);
  hasPin = $state(false);

  // Study helpers (absence monitor, today strip, GPA tools, announcements).
  study = $state<StudySettings>({ absenceThreshold: 25 });
  absence = $state<AbsenceReport | null>(null);
  briefing = $state<TodayBriefing | null>(null);
  gpa = $state<GpaOverview | null>(null);

  get announcements() {
    return this.#announcements.items;
  }
  set announcements(value) {
    this.#announcements.items = value;
  }
  get announcementsCheckedAt(): number | null {
    return this.#announcements.checkedAt;
  }
  set announcementsCheckedAt(value: number | null) {
    this.#announcements.checkedAt = value;
  }
  get announcementsSyncing(): boolean {
    return this.#announcements.syncing;
  }
  set announcementsSyncing(value: boolean) {
    this.#announcements.syncing = value;
  }
  get announcementsError(): string | null {
    return this.#announcements.error;
  }
  set announcementsError(value: string | null) {
    this.#announcements.error = value;
  }

  // Quick search palette (Ctrl+K).
  quickSearchOpen = $state(false);

  // Calendar (.ics) export state.
  get calendarBusy(): boolean {
    return this.#exports.calendarBusy;
  }
  set calendarBusy(value: boolean) {
    this.#exports.calendarBusy = value;
  }
  get calendarResult() {
    return this.#exports.calendarResult;
  }
  set calendarResult(value) {
    this.#exports.calendarResult = value;
  }

  #bound = false;
  #toastSeq = 0;
  #epoch = 0;

  #isCurrentSession(epoch: number, accountId?: string | null): boolean {
    if (epoch !== this.#epoch || this.locked) return false;
    if (accountId !== undefined && this.accountId !== accountId) return false;
    return true;
  }

  get hasAccount(): boolean {
    return this.accountId !== null;
  }

  get isAndroid(): boolean {
    return this.platform === 'android';
  }

  get isMobile(): boolean {
    return this.viewportWidth < 900;
  }

  updateViewport(): void {
    if (typeof window !== 'undefined') this.viewportWidth = window.innerWidth;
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
    this.applyStoredScale();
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
        await onAppLock(() => void this.handleAppLock());
        await onAndroidBack(() => void this.handleAndroidBack());
      } catch (e) {
        console.error('failed to bind backend events', e);
      }
      this.updateViewport();
      window.addEventListener('resize', () => this.updateViewport());
      document.addEventListener('visibilitychange', () => {
        if (document.visibilityState === 'visible') void this.handleResume();
      });
    }
    try {
      const [boot, sec, runtime] = await Promise.all([
        api.bootstrap(),
        // Fail closed: if security status cannot be read, assume locked.
        api.securityStatus().catch(() => ({ hasPin: true, locked: true })),
        api.runtimeInfo().catch(() => null),
      ]);
      if (runtime) this.platform = runtime.platform === 'android' ? 'android' : 'windows';
      this.hasPin = sec.hasPin;
      this.locked = boot.locked === true || sec.locked;
      if (!this.locked) {
        this.accountId = boot.accountId;
        this.cached = boot.cached;
      }
    } catch (e) {
      const err = toApiError(e);
      // Fail closed: never expose data when bootstrap/security lookup fails.
      this.hasPin = true;
      this.lockLocal();
      this.toast('error', err.message);
    }
    this.booted = true;
    void this.checkUpdate();
    if (this.locked) return;
    await this.#startSession();
  }

  /** Load assistant + cached/derived data once a session is available. */
  async #startSession(): Promise<void> {
    const epoch = this.#epoch;
    if (!this.accountId) {
      void this.loadSavedAccounts();
      return;
    }
    await assistant.init();
    if (!this.#isCurrentSession(epoch)) return;
    if (isMockMode()) {
      const mock = await mockModule();
      if (!this.#isCurrentSession(epoch)) return;
      const cfg = mock.mockBootConfig();
      if (cfg.conv) await assistant.openConversation(cfg.conv);
    } else {
      void this.syncNow();
    }
    void this.loadStudy();
    void this.loadAnnouncements();
    void this.loadGpa();
  }

  // ------------------------------------------------------- study / 1.2.0

  /** Load the absence threshold and computed reports from the backend. */
  async loadStudy(): Promise<void> {
    const epoch = this.#epoch;
    const accountId = this.accountId;
    if (!accountId || this.locked) return;
    try {
      const [settings, absence, briefing] = await Promise.all([
        api.studySettingsGet(),
        api.absenceReport(),
        api.todayBriefing(),
      ]);
      if (!this.#isCurrentSession(epoch, accountId)) return;
      this.study = settings;
      this.absence = absence;
      this.briefing = briefing;
    } catch {
      /* keep the previous snapshot */
    }
  }

  /** Refresh only the "today" strip (called periodically by TodayStrip). */
  async refreshBriefing(): Promise<void> {
    const epoch = this.#epoch;
    const accountId = this.accountId;
    if (!accountId || this.locked) return;
    try {
      const briefing = await api.todayBriefing();
      if (!this.#isCurrentSession(epoch, accountId)) return;
      this.briefing = briefing;
    } catch {
      /* keep the previous snapshot */
    }
  }

  /** Persist a new absence threshold and recompute the per-course report. */
  async setAbsenceThreshold(value: number): Promise<boolean> {
    const epoch = this.#epoch;
    const accountId = this.accountId;
    if (!accountId || this.locked) return false;
    const saved = await api.studySettingsSet({ absenceThreshold: value });
    if (!this.#isCurrentSession(epoch, accountId)) return false;
    this.study = saved;
    await this.loadStudy();
    return this.#isCurrentSession(epoch, accountId);
  }

  async loadGpa(): Promise<void> {
    const epoch = this.#epoch;
    const accountId = this.accountId;
    if (!accountId || this.locked) return;
    try {
      const gpa = await api.gpaOverview();
      if (!this.#isCurrentSession(epoch, accountId)) return;
      this.gpa = gpa;
    } catch {
      /* keep the previous snapshot */
    }
  }

  async loadAnnouncements(): Promise<void> {
    await this.#announcements.load();
  }

  /** Fetch the official announcements board (public data from cit.edu.ly). */
  async syncAnnouncements(manual = false): Promise<void> {
    await this.#announcements.sync(manual);
  }

  async openAnnouncement(id: number): Promise<void> {
    await this.#announcements.open(id);
  }

  focusAnnouncement(id: number): void {
    this.announcementFocus = { id, nonce: Date.now() };
    if (this.screen !== 'announcements') this.screen = 'announcements';
  }

  // ---------------------------------------------------------- calendar .ics

  async exportCalendar(kind: 'timetable' | 'exams'): Promise<void> {
    await this.#exports.exportCalendar(kind);
  }

  async openCalendarResult(): Promise<void> {
    await this.#exports.openCalendarResult();
  }

  async shareCalendarResult(): Promise<void> {
    await this.#exports.shareCalendarResult();
  }

  // ----------------------------------------------------------- quick search

  openQuickSearch(): void {
    if (!this.hasAccount || this.locked) return;
    this.quickSearchOpen = true;
  }

  closeQuickSearch(): void {
    this.quickSearchOpen = false;
  }

  toggleQuickSearch(): void {
    if (this.quickSearchOpen) this.closeQuickSearch();
    else this.openQuickSearch();
  }

  // ------------------------------------------------------ PIN lock (optional)

  async loadSecurity(): Promise<void> {
    const epoch = this.#epoch;
    try {
      const s = await api.securityStatus();
      if (epoch !== this.#epoch) return;
      this.hasPin = s.hasPin;
      this.locked = s.locked;
    } catch {
      if (epoch !== this.#epoch) return;
      // Fail closed: a failed security-status lookup must lock the app.
      this.hasPin = true;
      this.lockLocal();
    }
  }

  async setPin(pin: string, currentPin?: string | null): Promise<void> {
    const epoch = this.#epoch;
    const s = await api.securitySetPin(pin, currentPin);
    if (epoch !== this.#epoch) return;
    this.hasPin = s.hasPin;
    this.locked = s.locked;
  }

  async clearPin(pin: string): Promise<void> {
    const epoch = this.#epoch;
    const s = await api.securityClearPin(pin);
    if (epoch !== this.#epoch) return;
    this.hasPin = s.hasPin;
    this.locked = s.locked;
  }

  /** Clear all sensitive UI state and show the lock screen. */
  lockLocal(): void {
    this.#epoch++;
    this.locked = true;
    this.accountId = null;
    this.cached = null;
    this.absence = null;
    this.briefing = null;
    this.gpa = null;
    this.study = { absenceThreshold: 25 };
    this.live = {};
    this.syncRunning = false;
    this.syncError = null;
    this.syncErrorCode = null;
    this.loginRunning = false;
    this.loginError = null;
    this.savedAccounts = [];
    this.courseFocus = null;
    this.timetableFocus = null;
    this.announcementFocus = null;
    this.toasts = [];
    this.#announcements.reset();
    this.quickSearchOpen = false;
    this.chatOpen = false;
    this.chatReturnScreen = 'dashboard';
    this.mobileMoreOpen = false;
    this.screen = 'dashboard';
    this.#exports.reset();
    assistant.reset();
  }

  async lockNow(): Promise<void> {
    if (!this.hasPin || this.locked) return;
    try {
      const s = await api.securityLock();
      this.hasPin = s.hasPin;
      if (!s.locked) return;
      // The backend already cancelled any active assistant turn and closed
      // the command gate; clear local state immediately afterwards.
      this.lockLocal();
    } catch (e) {
      this.toast('error', toApiError(e).message);
    }
  }

  /** Called when Android backgrounds the app while a PIN is configured. */
  async handleAppLock(): Promise<void> {
    // Native onBackground has already cancelled the active turn and locked
    // the backend, so only local state needs clearing here.
    this.lockLocal();
  }

  /** Refresh lock state when the app returns to the foreground. */
  async handleResume(): Promise<void> {
    if (!this.hasPin && !this.locked) return;
    const epoch = this.#epoch;
    try {
      const sec = await api.securityStatus();
      if (epoch !== this.#epoch) return;
      this.hasPin = sec.hasPin;
      if (sec.locked && !this.locked) {
        await this.handleAppLock();
      }
    } catch {
      if (epoch !== this.#epoch) return;
      // Fail closed: if lock status cannot be confirmed, lock locally.
      this.hasPin = true;
      await this.handleAppLock();
    }
  }

  /** Android system back: overlays -> screens -> background the task. */
  async handleAndroidBack(): Promise<void> {
    if (this.printRequest || this.pdfBusy) return;
    if (typeof window !== 'undefined') {
      const ev = new CustomEvent('cit-back', { cancelable: true });
      window.dispatchEvent(ev);
      if (ev.defaultPrevented) return;
    }
    if (this.quickSearchOpen) {
      this.closeQuickSearch();
      return;
    }
    if (this.pdfResult) {
      this.pdfResult = null;
      return;
    }
    if (this.calendarResult) {
      this.calendarResult = null;
      return;
    }
    if (this.chatOpen) {
      this.closeChat();
      return;
    }
    if (this.mobileMoreOpen) {
      this.mobileMoreOpen = false;
      return;
    }
    if (this.screen === 'chat') {
      this.collapseChat();
      return;
    }
    if (this.screen !== 'dashboard') {
      this.go('dashboard');
      return;
    }
    try {
      await api.androidExitApp();
    } catch {
      /* nothing else to close */
    }
  }

  async verifyPin(pin: string): Promise<VerifyPinResult> {
    const epoch = this.#epoch;
    try {
      await api.securityVerifyPin(pin);
      if (epoch !== this.#epoch) {
        return { ok: false, throttled: false, message: 'تعذّر التحقق من رمز PIN.' };
      }
      this.locked = false;
      const resumed = await this.#resumeAfterUnlock();
      if (!resumed) {
        return {
          ok: false,
          throttled: false,
          message: 'تعذّر فتح الجلسة. حاول مرة أخرى.',
        };
      }
      return { ok: true, throttled: false, message: '' };
    } catch (e) {
      // Never unlock on any error; distinguish throttling from wrong PIN and
      // surface the structured retry delay from the backend.
      const err = toApiError(e);
      if (err.code === 'pin_throttled') {
        return {
          ok: false,
          throttled: true,
          retryAfterSecs: Math.max(1, err.retryAfterSecs ?? 1),
          message: err.message,
        };
      }
      return {
        ok: false,
        throttled: false,
        message: err.code === 'invalid_pin' ? err.message : err.message || 'تعذّر التحقق من رمز PIN.',
      };
    }
  }

  async #resumeAfterUnlock(): Promise<boolean> {
    const epoch = this.#epoch;
    try {
      const boot = await api.bootstrap();
      if (epoch !== this.#epoch) return false;
      this.accountId = boot.accountId;
      this.cached = boot.cached;
      await this.loadSecurity();
      if (epoch !== this.#epoch) return false;
    } catch (e) {
      if (epoch !== this.#epoch) return false;
      this.hasPin = true;
      this.lockLocal();
      this.toast('error', toApiError(e).message);
      return false;
    }
    // loadSecurity may have failed closed again; do not start the session.
    if (this.locked) return false;
    await this.#startSession();
    return epoch === this.#epoch && !this.locked;
  }

  /** Short Arabic description of the current screen for the AI assistant. */
  screenContext(): string | undefined {
    if (!this.hasAccount || this.locked) return undefined;
    const parts = [`الشاشة الحالية: ${SCREEN_TITLES[this.screen]}`];
    if (this.term) parts.push(`الفصل الحالي: ${this.term}`);
    if (
      (this.screen === 'dashboard' || this.screen === 'courses') &&
      this.absence &&
      this.absence.courses.length > 0
    ) {
      const risky = this.absence.courses
        .filter((c) => c.level === 'deprived' || c.level === 'near')
        .sort((a, b) => (b.worstPercent ?? 0) - (a.worstPercent ?? 0))
        .slice(0, 3)
        .map((c) => `${c.name} (${c.worstPercent ?? '؟'}% — ${c.level === 'deprived' ? 'محروم' : 'قريب'})`);
      if (risky.length > 0) parts.push(`مقررات تحتاج انتباهاً في الحرمان: ${risky.join('، ')}`);
    }
    if (this.screen === 'announcements') {
      parts.push(`عدد الإعلانات المحمّلة: ${this.announcements.length}`);
    }
    return parts.join(' — ');
  }



  // ------------------------------------------------------- device preferences

  get updateAvailable(): boolean {
    return this.#prefs.updateAvailable;
  }

  applyStoredTheme(): void {
    this.#prefs.applyStoredTheme();
  }

  applyTheme(): void {
    this.#prefs.applyTheme();
  }

  setTheme(theme: Theme): void {
    this.#prefs.setTheme(theme);
  }

  toggleTheme(): void {
    this.#prefs.toggleTheme();
  }

  applyStoredScale(): void {
    this.#prefs.applyStoredScale();
  }

  applyScale(): void {
    this.#prefs.applyScale();
  }

  setUiScale(scale: UiScale): void {
    this.#prefs.setUiScale(scale);
  }

  applyStoredPhoto(): void {
    this.#prefs.applyStoredPhoto();
  }

  applyPhotoVisibility(): void {
    this.#prefs.applyPhotoVisibility();
  }

  setShowPhoto(show: boolean): void {
    this.#prefs.setShowPhoto(show);
  }

  applyStoredUpdatePrefs(): void {
    this.#prefs.applyStoredUpdatePrefs();
  }

  setCheckUpdates(enabled: boolean): void {
    this.#prefs.setCheckUpdates(enabled);
  }

  /** Anonymous check of the public GitHub releases feed (silent on failure). */
  async checkUpdate(): Promise<void> {
    await this.#prefs.checkUpdate();
  }

  dismissUpdate(): void {
    this.#prefs.dismissUpdate();
  }

  async openUpdate(): Promise<void> {
    await this.#prefs.openUpdate();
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
    this.mobileMoreOpen = false;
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

  /** Return from the full-screen assistant to the previous screen. */
  collapseChat(): void {
    this.screen = this.chatReturnScreen === 'chat' ? 'dashboard' : this.chatReturnScreen;
    // On mobile the assistant is a full-screen page opened from a FAB; going
    // back should not reopen the floating widget.
    this.chatOpen = !this.isMobile;
    void assistant.refreshConversations();
  }

  // ------------------------------------------------------------------ PDF

  /** Export the current screen as a branded PDF file. */
  async exportPdf(): Promise<void> {
    await this.#exports.exportPdf();
  }

  /** Called by PrintDoc after the Android print adapter finished. */
  finishAndroidPdf(res: import('../types').PdfResult | null): void {
    this.#exports.finishAndroidPdf(res);
  }

  failAndroidPdf(message: string): void {
    this.#exports.failAndroidPdf(message);
  }

  async openPdfResult(): Promise<void> {
    await this.#exports.openPdfResult();
  }

  async sharePdfResult(): Promise<void> {
    await this.#exports.sharePdfResult();
  }

  handleNavigate(ev: NavigateEvent): void {
    const screen = ev.screen;
    if (!NAV_SCREENS.has(screen)) return;
    this.quickSearchOpen = false;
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
    const epoch = this.#epoch;
    const accountId = this.accountId;
    if (!accountId || this.locked) return;
    try {
      const cached = await api.getCached();
      if (!this.#isCurrentSession(epoch, accountId)) return;
      this.cached = cached;
    } catch {
      /* keep the previous snapshot */
    }
    if (!this.#isCurrentSession(epoch, accountId)) return;
    void this.loadStudy();
    void this.loadGpa();
    void this.loadAnnouncements();
  }

  handleSyncEvent(ev: SyncEvent): void {
    // Ignore late backend events once locked/logged out.
    if (this.locked || (!this.accountId && !this.loginRunning)) return;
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
    const epoch = this.#epoch;
    const accountId = this.accountId;
    if (this.syncRunning || !accountId || this.locked) return;
    const manual = opts.manual === true;
    this.syncRunning = true;
    this.live = {};
    try {
      const report = await api.syncNow();
      if (!this.#isCurrentSession(epoch, accountId)) return;
      if (report) {
        this.#applyReport(report, manual);
      } else {
        this.syncRunning = false;
      }
    } catch (e) {
      if (!this.#isCurrentSession(epoch, accountId)) return;
      const err = toApiError(e);
      this.syncRunning = false;
      this.syncError = err.message;
      this.syncErrorCode = err.code;
      if (manual) this.toast('error', err.message, 6000);
    } finally {
      if (this.#isCurrentSession(epoch, accountId)) await this.refreshCached();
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
    const epoch = this.#epoch;
    if (this.locked) return;
    try {
      const accounts = await api.listAccounts();
      if (epoch !== this.#epoch || this.locked) return;
      this.savedAccounts = accounts;
    } catch {
      if (epoch === this.#epoch && !this.locked) this.savedAccounts = [];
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

  async #completeLogin(res: LoginResult, epoch: number): Promise<boolean> {
    if (!this.#isCurrentSession(epoch)) return false;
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
    if (!this.#isCurrentSession(epoch)) return false;
    void this.loadStudy();
    void this.loadAnnouncements();
    void this.loadGpa();
    return true;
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
    const epoch = this.#epoch;
    this.#beginLogin();
    try {
      const res = await api.login(studentId.trim(), password);
      if (!this.#isCurrentSession(epoch)) return false;
      return await this.#completeLogin(res, epoch);
    } catch (e) {
      if (this.#isCurrentSession(epoch)) this.#loginFailed(e, false);
      return false;
    } finally {
      if (epoch === this.#epoch) {
        this.loginRunning = false;
        this.syncRunning = false;
        this.live = {};
      }
    }
  }

  /** One-click login to an account saved on this device. */
  async loginSaved(accountId: string): Promise<boolean> {
    if (this.loginRunning) return false;
    const epoch = this.#epoch;
    this.#beginLogin();
    try {
      const res = await api.loginSaved(accountId);
      if (!this.#isCurrentSession(epoch)) return false;
      return await this.#completeLogin(res, epoch);
    } catch (e) {
      if (this.#isCurrentSession(epoch)) this.#loginFailed(e, true);
      return false;
    } finally {
      if (epoch === this.#epoch) {
        this.loginRunning = false;
        this.syncRunning = false;
        this.live = {};
      }
    }
  }

  #resetLocal(): void {
    this.#epoch++;
    this.accountId = null;
    this.cached = null;
    this.live = {};
    this.syncRunning = false;
    this.syncError = null;
    this.syncErrorCode = null;
    this.loginRunning = false;
    this.loginError = null;
    this.courseFocus = null;
    this.timetableFocus = null;
    this.announcementFocus = null;
    this.quickSearchOpen = false;
    this.study = { absenceThreshold: 25 };
    this.absence = null;
    this.briefing = null;
    this.gpa = null;
    this.#announcements.reset();
    this.screen = 'dashboard';
    this.chatOpen = false;
    this.chatReturnScreen = 'dashboard';
    this.mobileMoreOpen = false;
    this.toasts = [];
    this.#exports.reset();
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
    if (!this.locked) this.toast('success', 'تم حذف الحساب وبياناته من هذا الجهاز.');
    return true;
  }

  /** Load the assistant panel and conversations after login/startup. */
  async reloadAssistant(): Promise<void> {
    await assistant.init();
  }
}

export const app = new AppStore();
