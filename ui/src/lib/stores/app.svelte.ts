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
  type Announcement,
  type CachedData,
  type CalendarExportResult,
  type GpaOverview,
  type LoginResult,
  type NavigateEvent,
  type PdfResult,
  type SectionKey,
  type SectionOutcome,
  type StudySettings,
  type SyncEvent,
  type SyncReport,
  type TodayBriefing,
  type UpdateInfo,
} from '../types';
import { assistant } from './assistant.svelte';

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

export type Theme = 'light' | 'dark';
export type UiScale = 'normal' | 'large' | 'xlarge' | 'xxlarge';

export const UI_SCALE_OPTIONS: { value: UiScale; label: string; percent: number; scale: number }[] = [
  { value: 'normal', label: 'عادي', percent: 100, scale: 1 },
  { value: 'large', label: 'كبير', percent: 110, scale: 1.1 },
  { value: 'xlarge', label: 'أكبر', percent: 120, scale: 1.2 },
  { value: 'xxlarge', label: 'ضخم', percent: 130, scale: 1.3 },
];

export function uiScaleValue(scale: UiScale): number {
  return UI_SCALE_OPTIONS.find((o) => o.value === scale)?.scale ?? 1;
}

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
const UI_SCALE_KEY = 'cit.uiScale';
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
  /** UI scale / font-size preference (remembered on this device). */
  uiScale = $state<UiScale>('normal');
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

  // Runtime platform (set from Rust at startup).
  platform = $state<'windows' | 'android'>('windows');
  viewportWidth = $state(typeof window !== 'undefined' ? window.innerWidth : 1280);
  /** Mobile "more" sheet (4+More bottom navigation). */
  mobileMoreOpen = $state(false);

  // PDF export state.
  pdfBusy = $state(false);
  pdfResult = $state<PdfResult | null>(null);
  /** Android in-app print document currently being rendered. */
  printRequest = $state<{ section: string; token: string } | null>(null);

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
  announcements = $state<Announcement[]>([]);
  announcementsCheckedAt = $state<number | null>(null);
  announcementsSyncing = $state(false);
  announcementsError = $state<string | null>(null);

  // Quick search palette (Ctrl+K).
  quickSearchOpen = $state(false);

  // Calendar (.ics) export state.
  calendarBusy = $state(false);
  calendarResult = $state<CalendarExportResult | null>(null);

  #bound = false;
  #toastSeq = 0;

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
    if (!this.accountId) {
      void this.loadSavedAccounts();
      return;
    }
    await assistant.init();
    if (isMockMode()) {
      const mock = await mockModule();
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
    if (!this.accountId || this.locked) return;
    try {
      const [settings, absence, briefing] = await Promise.all([
        api.studySettingsGet(),
        api.absenceReport(),
        api.todayBriefing(),
      ]);
      this.study = settings;
      this.absence = absence;
      this.briefing = briefing;
    } catch {
      /* keep the previous snapshot */
    }
  }

  /** Refresh only the "today" strip (called periodically by TodayStrip). */
  async refreshBriefing(): Promise<void> {
    if (!this.accountId || this.locked) return;
    try {
      this.briefing = await api.todayBriefing();
    } catch {
      /* keep the previous snapshot */
    }
  }

  /** Persist a new absence threshold and recompute the per-course report. */
  async setAbsenceThreshold(value: number): Promise<void> {
    const saved = await api.studySettingsSet({ absenceThreshold: value });
    this.study = saved;
    await this.loadStudy();
  }

  async loadGpa(): Promise<void> {
    if (!this.accountId || this.locked) return;
    try {
      this.gpa = await api.gpaOverview();
    } catch {
      /* keep the previous snapshot */
    }
  }

  async loadAnnouncements(): Promise<void> {
    if (this.locked) return;
    try {
      const cache = await api.announcementsCached();
      this.announcements = cache.items;
      this.announcementsCheckedAt = cache.lastCheckedAt;
    } catch {
      /* keep the previous snapshot */
    }
  }

  /** Fetch the official announcements board (public data from cit.edu.ly). */
  async syncAnnouncements(manual = false): Promise<void> {
    if (this.announcementsSyncing || this.locked) return;
    this.announcementsSyncing = true;
    this.announcementsError = null;
    try {
      const res = await api.announcementsSync();
      this.announcements = res.items;
      this.announcementsCheckedAt = res.checkedAt;
      if (manual) {
        const n = res.newIds.length;
        this.toast(
          'success',
          n > 0 ? `تم تحديث الإعلانات — ${n} ${n === 1 ? 'إعلان جديد' : 'إعلانات جديدة'}.` : 'تم تحديث الإعلانات.',
        );
      }
    } catch (e) {
      const err = toApiError(e);
      this.announcementsError = err.message;
      if (manual) this.toast('error', err.message, 6000);
    } finally {
      this.announcementsSyncing = false;
    }
  }

  async openAnnouncement(id: number): Promise<void> {
    try {
      await api.announcementsOpen(id);
    } catch (e) {
      this.toast('error', toApiError(e).message, 6000);
    }
  }

  focusAnnouncement(id: number): void {
    this.announcementFocus = { id, nonce: Date.now() };
    if (this.screen !== 'announcements') this.screen = 'announcements';
  }

  // ---------------------------------------------------------- calendar .ics

  async exportCalendar(kind: 'timetable' | 'exams'): Promise<void> {
    if (this.calendarBusy) return;
    this.calendarBusy = true;
    try {
      const res = await api.calendarExport(kind);
      this.calendarResult = res;
    } catch (e) {
      this.toast('error', toApiError(e).message, 6500);
    } finally {
      this.calendarBusy = false;
    }
  }

  async openCalendarResult(): Promise<void> {
    const res = this.calendarResult;
    if (!res || this.locked) return;
    try {
      await api.openExportedFile(res.path);
      this.calendarResult = null;
    } catch (e) {
      this.toast('error', toApiError(e).message, 6000);
    }
  }

  async shareCalendarResult(): Promise<void> {
    const res = this.calendarResult;
    if (!res || this.locked) return;
    try {
      await api.shareExportedFile(res.path);
    } catch (e) {
      this.toast('error', toApiError(e).message, 6000);
    }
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
    try {
      const s = await api.securityStatus();
      this.hasPin = s.hasPin;
      this.locked = s.locked;
    } catch {
      // Fail closed: a failed security-status lookup must lock the app.
      this.hasPin = true;
      this.lockLocal();
    }
  }

  async setPin(pin: string, currentPin?: string | null): Promise<void> {
    const s = await api.securitySetPin(pin, currentPin);
    this.hasPin = s.hasPin;
    this.locked = s.locked;
  }

  async clearPin(pin: string): Promise<void> {
    const s = await api.securityClearPin(pin);
    this.hasPin = s.hasPin;
    this.locked = s.locked;
  }

  /** Clear all sensitive UI state and show the lock screen. */
  lockLocal(): void {
    this.locked = true;
    this.accountId = null;
    this.cached = null;
    this.absence = null;
    this.briefing = null;
    this.gpa = null;
    this.announcements = [];
    this.announcementsCheckedAt = null;
    this.quickSearchOpen = false;
    this.chatOpen = false;
    this.mobileMoreOpen = false;
    this.screen = 'dashboard';
    this.calendarResult = null;
    this.pdfResult = null;
    this.printRequest = null;
    this.pdfBusy = false;
    assistant.reset();
  }

  async lockNow(): Promise<void> {
    if (!this.hasPin || this.locked) return;
    try {
      const s = await api.securityLock();
      this.hasPin = s.hasPin;
      if (!s.locked) return;
      if (assistant.streaming) {
        try {
          await assistant.cancel();
        } catch {
          /* ignore */
        }
      }
      this.lockLocal();
    } catch (e) {
      this.toast('error', toApiError(e).message);
    }
  }

  /** Called when Android backgrounds the app while a PIN is configured. */
  async handleAppLock(): Promise<void> {
    if (assistant.streaming) {
      try {
        await assistant.cancel();
      } catch {
        /* ignore */
      }
    }
    this.lockLocal();
  }

  /** Refresh lock state when the app returns to the foreground. */
  async handleResume(): Promise<void> {
    if (!this.hasPin && !this.locked) return;
    try {
      const sec = await api.securityStatus();
      this.hasPin = sec.hasPin;
      if (sec.locked && !this.locked) {
        await this.handleAppLock();
      }
    } catch {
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
    try {
      await api.securityVerifyPin(pin);
      this.locked = false;
      await this.#resumeAfterUnlock();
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

  async #resumeAfterUnlock(): Promise<void> {
    try {
      const boot = await api.bootstrap();
      this.accountId = boot.accountId;
      this.cached = boot.cached;
      await this.loadSecurity();
    } catch (e) {
      this.hasPin = true;
      this.lockLocal();
      this.toast('error', toApiError(e).message);
      return;
    }
    // loadSecurity may have failed closed again; do not start the session.
    if (this.locked) return;
    await this.#startSession();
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

  // --------------------------------------------------------------- UI scale

  applyStoredScale(): void {
    let saved: string | null = null;
    try {
      saved = localStorage.getItem(UI_SCALE_KEY);
    } catch {
      saved = null;
    }
    const valid = UI_SCALE_OPTIONS.some((o) => o.value === saved);
    this.uiScale = valid ? (saved as UiScale) : 'normal';
    this.applyScale();
  }

  applyScale(): void {
    const root = document.documentElement;
    root.dataset.uiScale = this.uiScale;
    root.style.setProperty('--ui-scale', String(uiScaleValue(this.uiScale)));
  }

  setUiScale(scale: UiScale): void {
    if (!UI_SCALE_OPTIONS.some((o) => o.value === scale)) return;
    this.uiScale = scale;
    try {
      localStorage.setItem(UI_SCALE_KEY, scale);
    } catch {
      /* storage may be unavailable */
    }
    this.applyScale();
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
    const section = this.screen;
    if (this.locked || this.pdfBusy || !PRINTABLE_SCREENS.has(section)) return;
    this.pdfBusy = true;
    this.printRequest = null;
    try {
      if (this.isAndroid) {
        // Android renders PrintDoc.svelte in the current WebView; PrintDoc calls
        // print_ready(token), which drives the native print adapter.
        const ticket = await api.beginExportPdf(section, this.theme);
        this.printRequest = { section, token: ticket.token };
      } else {
        const res = await api.exportPdf(section, this.theme);
        this.pdfResult = res;
        this.pdfBusy = false;
      }
    } catch (e) {
      this.pdfBusy = false;
      this.printRequest = null;
      this.toast('error', toApiError(e).message, 6500);
    }
  }

  /** Called by PrintDoc after the Android print adapter finished. */
  finishAndroidPdf(res: PdfResult | null): void {
    this.printRequest = null;
    this.pdfBusy = false;
    if (res) this.pdfResult = res;
  }

  failAndroidPdf(message: string): void {
    this.printRequest = null;
    this.pdfBusy = false;
    this.toast('error', message, 6500);
  }

  async openPdfResult(): Promise<void> {
    const res = this.pdfResult;
    if (!res || this.locked) return;
    try {
      await api.openExportedFile(res.path);
      this.pdfResult = null;
    } catch (e) {
      this.toast('error', toApiError(e).message, 6000);
    }
  }

  async sharePdfResult(): Promise<void> {
    const res = this.pdfResult;
    if (!res || this.locked) return;
    try {
      await api.shareExportedFile(res.path);
    } catch (e) {
      this.toast('error', toApiError(e).message, 6000);
    }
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
    if (!this.accountId) return;
    try {
      this.cached = await api.getCached();
    } catch {
      /* keep the previous snapshot */
    }
    void this.loadStudy();
    void this.loadGpa();
    void this.loadAnnouncements();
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
    void this.loadStudy();
    void this.loadAnnouncements();
    void this.loadGpa();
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
    this.announcementFocus = null;
    this.quickSearchOpen = false;
    this.calendarResult = null;
    this.study = { absenceThreshold: 25 };
    this.absence = null;
    this.briefing = null;
    this.gpa = null;
    this.announcements = [];
    this.announcementsCheckedAt = null;
    this.announcementsError = null;
    this.announcementsSyncing = false;
    this.screen = 'dashboard';
    this.chatOpen = false;
    this.chatReturnScreen = 'dashboard';
    this.mobileMoreOpen = false;
    this.pdfResult = null;
    this.printRequest = null;
    this.pdfBusy = false;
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
