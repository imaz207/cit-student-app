import { afterEach, describe, expect, it, vi } from 'vitest';
import { api } from '../api';
import type { GpaOverview, LoginResult, StudySettings, TodayBriefing } from '../types';
import { app } from './app.svelte';

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

afterEach(() => {
  app.lockLocal();
  app.locked = false;
  app.hasPin = false;
  app.toasts = [];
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

describe('AppStore async session race guards', () => {
  it('ignores study, briefing and GPA responses that resolve after lock', async () => {
    const study = deferred<StudySettings>();
    const briefing = deferred<TodayBriefing>();
    const gpa = deferred<GpaOverview>();
    vi.spyOn(api, 'studySettingsGet').mockReturnValue(study.promise);
    vi.spyOn(api, 'absenceReport').mockResolvedValue({
      threshold: 25,
      courses: [],
      deprivedCount: 0,
      nearCount: 0,
      evaluatedCount: 0,
      overallPercent: null,
      overallHours: null,
    });
    vi.spyOn(api, 'todayBriefing')
      .mockReturnValueOnce(briefing.promise)
      .mockReturnValueOnce(briefing.promise);
    vi.spyOn(api, 'gpaOverview').mockReturnValue(gpa.promise);

    app.accountId = 'acc_test';
    const loading = Promise.all([app.loadStudy(), app.refreshBriefing(), app.loadGpa()]);
    app.lockLocal();

    study.resolve({ absenceThreshold: 60 });
    briefing.resolve({
      weekday: 'الأحد',
      nextLecture: null,
      nextExam: null,
      absence: null,
    });
    gpa.resolve({
      trend: [],
      cumulativeGpa: 3.5,
      cumulativePoints: 0,
      cumulativeUnits: 0,
      cumulativeAvailable: true,
      cumulativeNote: null,
      currentCourses: [],
      gradeScale: [],
    });
    await loading;

    expect(app.study.absenceThreshold).toBe(25);
    expect(app.absence).toBeNull();
    expect(app.briefing).toBeNull();
    expect(app.gpa).toBeNull();
  });

  it('does not complete a login after the app locked', async () => {
    const login = deferred<LoginResult>();
    vi.spyOn(api, 'login').mockReturnValue(login.promise);
    const pending = app.login('123456', 'secret');
    expect(app.loginRunning).toBe(true);
    app.lockLocal();
    login.resolve({
      report: {
        accountId: 'acc_test',
        startedAt: 0,
        finishedAt: 0,
        results: [],
        reauthenticated: false,
        error: null,
      },
      cached: { account: null } as LoginResult['cached'],
    });

    await expect(pending).resolves.toBe(false);
    expect(app.accountId).toBeNull();
    expect(app.cached).toBeNull();
    expect(app.locked).toBe(true);
    expect(app.loginRunning).toBe(false);
  });

  it('drops a PDF result that finishes after lock', async () => {
    const pdf = deferred<{ path: string; fileName: string; section: string }>();
    vi.spyOn(api, 'exportPdf').mockReturnValue(pdf.promise);
    app.screen = 'dashboard';
    const pending = app.exportPdf();
    app.lockLocal();
    pdf.resolve({ path: 'C:/tmp/private.pdf', fileName: 'private.pdf', section: 'dashboard' });
    await pending;

    expect(app.pdfResult).toBeNull();
    expect(app.pdfBusy).toBe(false);
  });
});
