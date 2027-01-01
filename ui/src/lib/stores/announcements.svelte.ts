// Official announcements board: cached snapshot, background sync and open action.

import { api, toApiError } from '../api';
import type { Announcement } from '../types';

export class AnnouncementsStore {
  items = $state<Announcement[]>([]);
  checkedAt = $state<number | null>(null);
  syncing = $state(false);
  error = $state<string | null>(null);

  #isLocked: () => boolean;
  #onToast: (kind: 'success' | 'error', message: string, timeout?: number) => void;
  #generation = 0;

  constructor(
    isLocked: () => boolean,
    onToast: (kind: 'success' | 'error', message: string, timeout?: number) => void,
  ) {
    this.#isLocked = isLocked;
    this.#onToast = onToast;
  }

  /** Drop visible state and invalidate in-flight requests (lock/logout). */
  reset(): void {
    this.#generation++;
    this.items = [];
    this.checkedAt = null;
    this.syncing = false;
    this.error = null;
  }

  async load(): Promise<void> {
    if (this.#isLocked()) return;
    const gen = this.#generation;
    try {
      const cache = await api.announcementsCached();
      if (gen !== this.#generation || this.#isLocked()) return;
      this.items = cache.items;
      this.checkedAt = cache.lastCheckedAt;
    } catch {
      /* keep the previous snapshot */
    }
  }

  /** Fetch the official announcements board (public data from cit.edu.ly). */
  async sync(manual = false): Promise<void> {
    if (this.syncing || this.#isLocked()) return;
    const gen = this.#generation;
    this.syncing = true;
    this.error = null;
    try {
      const res = await api.announcementsSync();
      if (gen !== this.#generation || this.#isLocked()) return;
      this.items = res.items;
      this.checkedAt = res.checkedAt;
      if (manual) {
        const n = res.newIds.length;
        this.#onToast(
          'success',
          n > 0
            ? `تم تحديث الإعلانات — ${n} ${n === 1 ? 'إعلان جديد' : 'إعلانات جديدة'}.`
            : 'تم تحديث الإعلانات.',
        );
      }
    } catch (e) {
      if (gen !== this.#generation || this.#isLocked()) return;
      const err = toApiError(e);
      this.error = err.message;
      if (manual) this.#onToast('error', err.message, 6000);
    } finally {
      if (gen === this.#generation) this.syncing = false;
    }
  }

  async open(id: number): Promise<void> {
    try {
      await api.announcementsOpen(id);
    } catch (e) {
      this.#onToast('error', toApiError(e).message, 6000);
    }
  }
}
