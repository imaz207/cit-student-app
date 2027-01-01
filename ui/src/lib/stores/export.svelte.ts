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

  constructor(deps: ExportDeps) {
    this.#deps = deps;
  }

  /** Export the current screen as a branded PDF file. */
  async exportPdf(): Promise<void> {
    const section = this.#deps.getScreen();
    if (this.#deps.isLocked() || this.pdfBusy || !PRINTABLE_SCREENS.has(section)) return;
    this.pdfBusy = true;
    this.printRequest = null;
    try {
      if (this.#deps.isAndroid()) {
        // Android renders PrintDoc.svelte in the current WebView; PrintDoc calls
        // print_ready(token), which drives the native print adapter.
        const ticket = await api.beginExportPdf(section, this.#deps.getTheme());
        this.printRequest = { section, token: ticket.token };
      } else {
        const res = await api.exportPdf(section, this.#deps.getTheme());
        this.pdfResult = res;
        this.pdfBusy = false;
      }
    } catch (e) {
      this.pdfBusy = false;
      this.printRequest = null;
      this.#deps.onError(toApiError(e).message, 6500);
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
    this.#deps.onError(message, 6500);
  }

  async openPdfResult(): Promise<void> {
    const res = this.pdfResult;
    if (!res || this.#deps.isLocked()) return;
    try {
      await api.openExportedFile(res.path);
      this.pdfResult = null;
    } catch (e) {
      this.#deps.onError(toApiError(e).message, 6000);
    }
  }

  async sharePdfResult(): Promise<void> {
    const res = this.pdfResult;
    if (!res || this.#deps.isLocked()) return;
    try {
      await api.shareExportedFile(res.path);
    } catch (e) {
      this.#deps.onError(toApiError(e).message, 6000);
    }
  }

  async exportCalendar(kind: 'timetable' | 'exams'): Promise<void> {
    if (this.calendarBusy) return;
    this.calendarBusy = true;
    try {
      const res = await api.calendarExport(kind);
      this.calendarResult = res;
    } catch (e) {
      this.#deps.onError(toApiError(e).message, 6500);
    } finally {
      this.calendarBusy = false;
    }
  }

  async openCalendarResult(): Promise<void> {
    const res = this.calendarResult;
    if (!res || this.#deps.isLocked()) return;
    try {
      await api.openExportedFile(res.path);
      this.calendarResult = null;
    } catch (e) {
      this.#deps.onError(toApiError(e).message, 6000);
    }
  }

  async shareCalendarResult(): Promise<void> {
    const res = this.calendarResult;
    if (!res || this.#deps.isLocked()) return;
    try {
      await api.shareExportedFile(res.path);
    } catch (e) {
      this.#deps.onError(toApiError(e).message, 6000);
    }
  }
}
