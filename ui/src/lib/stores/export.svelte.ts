// PDF and calendar (.ics) export state and actions.

import { api, toApiError } from '../api';
import type { CalendarExportResult, PdfResult } from '../types';
import type { Theme } from './preferences.svelte';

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

interface ExportDeps {
  getScreen: () => string;
  isLocked: () => boolean;
  isAndroid: () => boolean;
  getTheme: () => Theme;
  onError: (message: string, timeout?: number) => void;
}

export class ExportStore {
  pdfBusy = $state(false);
  pdfResult = $state<PdfResult | null>(null);
  printRequest = $state<{ section: string; token: string } | null>(null);
  calendarBusy = $state(false);
  calendarResult = $state<CalendarExportResult | null>(null);

  #deps: ExportDeps;
  #generation = 0;

  constructor(deps: ExportDeps) {
    this.#deps = deps;
  }

  /** Clear results/busy flags and invalidate in-flight exports (lock/logout). */
  reset(): void {
    this.#generation++;
    this.pdfBusy = false;
    this.pdfResult = null;
    this.printRequest = null;
    this.calendarBusy = false;
    this.calendarResult = null;
  }

  /** Export the current screen as a branded PDF file. */
  async exportPdf(): Promise<void> {
    const section = this.#deps.getScreen();
    if (this.#deps.isLocked() || this.pdfBusy || !PRINTABLE_SCREENS.has(section)) return;
    const gen = this.#generation;
    this.pdfBusy = true;
    this.printRequest = null;
    try {
      if (this.#deps.isAndroid()) {
        // Android renders PrintDoc.svelte in the current WebView; PrintDoc calls
        // print_ready(token), which drives the native print adapter.
        const ticket = await api.beginExportPdf(section, this.#deps.getTheme());
        if (gen !== this.#generation) return;
        this.printRequest = { section, token: ticket.token };
      } else {
        const res = await api.exportPdf(section, this.#deps.getTheme());
        if (gen !== this.#generation) return;
        this.pdfResult = res;
        this.pdfBusy = false;
      }
    } catch (e) {
      if (gen !== this.#generation) return;
      this.pdfBusy = false;
      this.printRequest = null;
      this.#deps.onError(toApiError(e).message, 6500);
    }
  }

  /** Called by PrintDoc after the Android print adapter finished. */
  finishAndroidPdf(res: PdfResult | null): void {
    if (this.#deps.isLocked() || !this.printRequest) return;
    this.printRequest = null;
    this.pdfBusy = false;
    if (res) this.pdfResult = res;
  }

  failAndroidPdf(message: string): void {
    if (this.#deps.isLocked()) return;
    this.printRequest = null;
    this.pdfBusy = false;
    this.#deps.onError(message, 6500);
  }

  async openPdfResult(): Promise<void> {
    const res = this.pdfResult;
    if (!res || this.#deps.isLocked()) return;
    const gen = this.#generation;
    try {
      await api.openExportedFile(res.path);
      if (gen === this.#generation) this.pdfResult = null;
    } catch (e) {
      if (gen === this.#generation) this.#deps.onError(toApiError(e).message, 6000);
    }
  }

  async sharePdfResult(): Promise<void> {
    const res = this.pdfResult;
    if (!res || this.#deps.isLocked()) return;
    const gen = this.#generation;
    try {
      await api.shareExportedFile(res.path);
    } catch (e) {
      if (gen === this.#generation) this.#deps.onError(toApiError(e).message, 6000);
    }
  }

  async exportCalendar(kind: 'timetable' | 'exams'): Promise<void> {
    if (this.calendarBusy || this.#deps.isLocked()) return;
    const gen = this.#generation;
    this.calendarBusy = true;
    try {
      const res = await api.calendarExport(kind);
      if (gen !== this.#generation) return;
      this.calendarResult = res;
    } catch (e) {
      if (gen !== this.#generation) return;
      this.#deps.onError(toApiError(e).message, 6500);
    } finally {
      if (gen === this.#generation) this.calendarBusy = false;
    }
  }

  async openCalendarResult(): Promise<void> {
    const res = this.calendarResult;
    if (!res || this.#deps.isLocked()) return;
    const gen = this.#generation;
    try {
      await api.openExportedFile(res.path);
      if (gen === this.#generation) this.calendarResult = null;
    } catch (e) {
      if (gen === this.#generation) this.#deps.onError(toApiError(e).message, 6000);
    }
  }

  async shareCalendarResult(): Promise<void> {
    const res = this.calendarResult;
    if (!res || this.#deps.isLocked()) return;
    const gen = this.#generation;
    try {
      await api.shareExportedFile(res.path);
    } catch (e) {
      if (gen === this.#generation) this.#deps.onError(toApiError(e).message, 6000);
    }
  }
}
