import { afterEach, describe, expect, it, vi } from 'vitest';
import { api } from '../api';
import { PreferencesStore } from './preferences.svelte';

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.removeItem('cit.checkUpdates');
  localStorage.removeItem('cit.dismissedUpdate');
});

describe('PreferencesStore', () => {
  it('applies and persists theme, scale and photo preferences', () => {
    const prefs = new PreferencesStore();
    prefs.applyStoredTheme();
    expect(prefs.theme).toBe('light');
    prefs.setTheme('dark');
    expect(prefs.theme).toBe('dark');
    expect(localStorage.getItem('cit.theme')).toBe('dark');
    expect(document.documentElement.dataset.theme).toBe('dark');

    prefs.setUiScale('xlarge');
    expect(prefs.uiScale).toBe('xlarge');
    expect(localStorage.getItem('cit.uiScale')).toBe('xlarge');
    expect(document.documentElement.style.getPropertyValue('--ui-scale')).toBe('1.2');

    prefs.setShowPhoto(false);
    expect(prefs.showPhoto).toBe(false);
    expect(document.documentElement.dataset.photo).toBe('off');
  });

  it('ignores invalid stored scale values and restores defaults', () => {
    localStorage.setItem('cit.uiScale', 'huge');
    const prefs = new PreferencesStore();
    prefs.applyStoredScale();
    expect(prefs.uiScale).toBe('normal');
  });

  it('drops an in-flight update result after update checks are disabled', async () => {
    let resolveUpdate!: (value: Awaited<ReturnType<typeof api.checkUpdate>>) => void;
    const pending = new Promise<Awaited<ReturnType<typeof api.checkUpdate>>>((resolve) => {
      resolveUpdate = resolve;
    });
    vi.spyOn(api, 'checkUpdate').mockReturnValue(pending);
    const prefs = new PreferencesStore();
    prefs.checkUpdates = true;
    const checking = prefs.checkUpdate();
    prefs.setCheckUpdates(false);
    resolveUpdate({
      available: true,
      currentVersion: '1.3.2',
      latestVersion: '9.0.0',
      url: 'https://example.invalid/release',
    });
    await checking;

    expect(prefs.updateInfo).toBeNull();
    expect(prefs.updateAvailable).toBe(false);
  });
});
