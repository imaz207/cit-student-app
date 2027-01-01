import { describe, expect, it } from 'vitest';
import { PreferencesStore } from './preferences.svelte';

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
});
