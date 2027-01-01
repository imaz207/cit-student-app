// Device-local appearance, UI scale, photo visibility and update preferences.

import { api, toApiError } from '../api';
import type { UpdateInfo } from '../types';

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

const THEME_KEY = 'cit.theme';
const UI_SCALE_KEY = 'cit.uiScale';
const PHOTO_KEY = 'cit.showPhoto';
const CHECK_UPDATES_KEY = 'cit.checkUpdates';
const DISMISSED_UPDATE_KEY = 'cit.dismissedUpdate';

export class PreferencesStore {
  theme = $state<Theme>('light');
  uiScale = $state<UiScale>('normal');
  showPhoto = $state(true);
  checkUpdates = $state(true);
  updateInfo = $state<UpdateInfo | null>(null);
  dismissedUpdate = $state<string | null>(null);

  #onError: (message: string) => void;

  constructor(onError: (message: string) => void = () => {}) {
    this.#onError = onError;
  }

  get updateAvailable(): boolean {
    const info = this.updateInfo;
    return !!info && info.available && info.latestVersion !== this.dismissedUpdate;
  }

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
      if (!this.checkUpdates) return;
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
      this.#onError(toApiError(e).message);
    }
  }
}
