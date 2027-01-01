import { afterEach, describe, expect, it, vi } from 'vitest';
import { api } from '../api';
import { app } from './app.svelte';

afterEach(() => {
  app.locked = false;
  app.screen = 'dashboard';
  app.pdfResult = null;
  vi.restoreAllMocks();
});

describe('AppStore facade delegation', () => {
  it('keeps theme and UI scale reactive through the preferences module', () => {
    app.setTheme('dark');
    expect(app.theme).toBe('dark');
    expect(localStorage.getItem('cit.theme')).toBe('dark');

    app.setUiScale('large');
    expect(app.uiScale).toBe('large');
    expect(document.documentElement.dataset.uiScale).toBe('large');
  });

  it('delegates PDF export and respects the lock/screen guards', async () => {
    const exportSpy = vi.spyOn(api, 'exportPdf').mockResolvedValue({
      path: 'C:/tmp/file.pdf',
      fileName: 'file.pdf',
      section: 'dashboard',
    });
    app.locked = true;
    await app.exportPdf();
    expect(exportSpy).not.toHaveBeenCalled();

    app.locked = false;
    app.screen = 'dashboard';
    await app.exportPdf();
    expect(exportSpy).toHaveBeenCalledTimes(1);
    expect(app.pdfResult?.fileName).toBe('file.pdf');
    expect(app.pdfBusy).toBe(false);
  });
});
