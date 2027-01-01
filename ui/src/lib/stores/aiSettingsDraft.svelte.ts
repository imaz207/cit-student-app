// Draft state and actions for the assistant settings section. Keeping this
// controller outside the Settings component makes the save/test/list flows
// independent from the surrounding settings navigation.

import { api, toApiError } from '../api';
import { app } from './app.svelte';
import { assistant } from './assistant.svelte';
import { modelDisplayName, normalizeAr } from '../format';
import type { AiSettings, ProviderPreset, ToolMode } from '../types';

export interface Note {
  ok: boolean;
  text: string;
}

export interface TestState {
  ok: boolean;
  message: string;
  modelsCount: number;
}

export const toolModes: { value: ToolMode; label: string; desc: string }[] = [
  {
    value: 'auto',
    label: 'تلقائي',
    desc: 'يستخدم الأدوات إن دعمها المزوّد، وإلا يتحول تلقائياً لوضع السياق المختصر.',
  },
  {
    value: 'on',
    label: 'تشغيل دائماً',
    desc: 'يُلزم المساعد باستخدام الأدوات. مناسب للمزوّدات التي تدعم استدعاء الأدوات.',
  },
  {
    value: 'off',
    label: 'إيقاف',
    desc: 'بدون أدوات: يُرسل ملخص مختصر لبياناتك مع سؤالك في كل رسالة.',
  },
];

export function cloneSettings(s: AiSettings): AiSettings {
  return {
    providerId: s.providerId,
    baseUrl: s.baseUrl,
    model: s.model,
    toolMode: s.toolMode,
    includeContact: s.includeContact,
    redactPersonal: s.redactPersonal,
    customInstructions: s.customInstructions,
    models: [...s.models],
    supportsTools: s.supportsTools,
  };
}

export class AiSettingsDraft {
  loaded = $state(assistant.settingsLoaded);
  loadError = $state<string | null>(null);
  draft = $state<AiSettings>(cloneSettings(assistant.settings));
  baseline = $state(JSON.stringify(cloneSettings(assistant.settings)));

  keyInput = $state('');
  showKey = $state(false);
  keyExists = $state(false);
  keyMessage = $state<Note | null>(null);
  confirmDeleteKey = $state(false);
  savingKey = $state(false);

  testing = $state(false);
  listing = $state(false);
  saving = $state(false);
  testState = $state<TestState | null>(null);
  modelMessage = $state<Note | null>(null);

  modelPickerOpen = $state(false);
  modelQuery = $state('');
  manualModel = $state(false);
  modelSearchInput = $state<HTMLInputElement | null>(null);
  modelTrigger = $state<HTMLButtonElement | null>(null);
  activeModelIndex = $state(0);

  #keyCheckProvider = '';

  dirty = $derived(JSON.stringify(this.draft) !== this.baseline);
  currentPreset = $derived<ProviderPreset | null>(
    assistant.presets.find((p) => p.id === this.draft.providerId) ?? null,
  );
  isCustomProvider = $derived(this.currentPreset?.needsBaseUrl === true);
  keyPlaceholder = $derived(this.currentPreset?.keyPlaceholder || 'مفتاح API');
  hasProvider = $derived(this.draft.providerId.trim().length > 0);
  ready = $derived(
    this.hasProvider &&
      this.keyExists &&
      this.draft.baseUrl.trim().length > 0 &&
      this.draft.model.trim().length > 0,
  );
  customCount = $derived(this.draft.customInstructions.length);
  modelLabel = $derived(this.draft.model ? modelDisplayName(this.draft.model) : '');
  showManualModel = $derived(this.manualModel || this.draft.models.length === 0);
  filteredModels = $derived.by(() => {
    const q = normalizeAr(this.modelQuery);
    if (!q) return this.draft.models;
    return this.draft.models.filter(
      (id) => normalizeAr(id).includes(q) || normalizeAr(modelDisplayName(id)).includes(q),
    );
  });
  activeModelId = $derived(
    this.filteredModels[this.activeModelIndex]
      ? `model-opt-${this.activeModelIndex}`
      : undefined,
  );

  syncFromSaved = (): void => {
    this.draft = cloneSettings(assistant.settings);
    this.baseline = JSON.stringify(cloneSettings(assistant.settings));
    if (assistant.savedProviderId === this.draft.providerId) {
      this.keyExists = assistant.hasApiKey;
    }
  };

  ensureLoaded = async (): Promise<void> => {
    if (assistant.settingsLoaded) {
      this.syncFromSaved();
      this.loaded = true;
      return;
    }
    try {
      await assistant.refreshState();
      if (app.locked) return;
      this.loadError = null;
    } catch (e) {
      if (app.locked) return;
      this.loadError = toApiError(e).message;
    }
    this.syncFromSaved();
    this.loaded = true;
  };

  checkStoredKey = (): void => {
    const pid = this.draft.providerId.trim();
    if (!this.loaded) return;
    if (!pid) {
      this.#keyCheckProvider = '';
      this.keyExists = false;
      return;
    }
    if (pid === this.#keyCheckProvider) return;
    this.#keyCheckProvider = pid;
    void (async () => {
      try {
        const has = await api.assistantHasApiKey(pid);
        if (this.draft.providerId.trim() === pid) {
          this.keyExists = has;
        } else if (this.#keyCheckProvider === pid) {
          // Provider changed while this request was in flight: allow a fresh
          // check if the user switches back later.
          this.#keyCheckProvider = '';
        }
      } catch {
        if (this.#keyCheckProvider === pid) this.#keyCheckProvider = '';
      }
    })();
  };

  snap = (): AiSettings => $state.snapshot(this.draft) as AiSettings;

  reloadFromBackend = async (): Promise<void> => {
    await assistant.refreshState();
    if (app.locked) return;
    this.draft = cloneSettings(assistant.settings);
    this.baseline = JSON.stringify(cloneSettings(assistant.settings));
    if (assistant.savedProviderId === this.draft.providerId) {
      this.keyExists = assistant.hasApiKey;
    }
    this.modelPickerOpen = false;
    this.modelQuery = '';
    this.manualModel = false;
  };

  selectProvider = (providerId: string): void => {
    const p = assistant.presets.find((x) => x.id === providerId);
    if (!p) {
      this.draft.providerId = '';
      this.draft.baseUrl = '';
      this.draft.model = '';
      this.draft.models = [];
      this.draft.supportsTools = null;
      this.keyExists = false;
      this.#keyCheckProvider = '';
    } else {
      if (this.draft.providerId === p.id) return;
      this.draft.providerId = p.id;
      this.draft.baseUrl = p.defaultBaseUrl;
      this.draft.model = p.defaultModel;
      this.draft.models = [];
      this.draft.supportsTools = null;
      this.keyExists = false;
      this.#keyCheckProvider = '';
    }
    this.manualModel = false;
    this.modelPickerOpen = false;
    this.modelQuery = '';
    this.keyInput = '';
    this.showKey = false;
    this.keyMessage = null;
    this.confirmDeleteKey = false;
    this.testState = null;
    this.modelMessage = null;
  };

  chooseModel = (id: string): void => {
    this.draft.model = id;
    this.manualModel = false;
    this.closeModelPicker();
  };

  closeModelPicker = (focusTrigger = true): void => {
    this.modelPickerOpen = false;
    this.modelQuery = '';
    if (focusTrigger) queueMicrotask(() => this.modelTrigger?.focus());
  };

  toggleModelPicker = (): void => {
    this.modelPickerOpen = !this.modelPickerOpen;
    if (this.modelPickerOpen) {
      this.modelQuery = '';
      const selected = this.draft.models.indexOf(this.draft.model);
      this.activeModelIndex = selected >= 0 ? selected : 0;
    }
  };

  onModelSearchKeydown = (e: KeyboardEvent): void => {
    const items = this.filteredModels;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (items.length > 0) this.activeModelIndex = (this.activeModelIndex + 1) % items.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (items.length > 0) {
        this.activeModelIndex = (this.activeModelIndex - 1 + items.length) % items.length;
      }
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const id = items[this.activeModelIndex];
      if (id) this.chooseModel(id);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      this.closeModelPicker();
    }
  };

  onWindowClick = (e: MouseEvent): void => {
    if (!this.modelPickerOpen) return;
    const el = e.target as HTMLElement | null;
    if (!el || !el.closest('.model-picker')) this.modelPickerOpen = false;
  };

  onWindowKeydown = (e: KeyboardEvent): void => {
    if (e.defaultPrevented) return;
    if (e.key === 'Escape' && this.modelPickerOpen) this.closeModelPicker();
  };

  discardChanges = (): void => {
    this.draft = cloneSettings(assistant.settings);
    this.baseline = JSON.stringify(cloneSettings(assistant.settings));
    this.keyInput = '';
    this.showKey = false;
    this.keyMessage = null;
    this.confirmDeleteKey = false;
    this.testState = null;
    this.modelMessage = null;
    this.manualModel = false;
    this.modelPickerOpen = false;
    this.modelQuery = '';
  };

  saveSettings = async (): Promise<void> => {
    if (this.saving || !this.dirty) return;
    if (!this.draft.providerId.trim()) {
      app.toast('error', 'اختر مزوّد المساعد أولاً.', 4500);
      return;
    }
    this.saving = true;
    try {
      await api.assistantSaveSettings(this.snap());
      if (app.locked) return;
      await this.reloadFromBackend();
      if (app.locked) return;
      app.toast('success', 'تم حفظ إعدادات المساعد.');
    } catch (e) {
      if (!app.locked) app.toast('error', toApiError(e).message, 6000);
    } finally {
      this.saving = false;
    }
  };

  saveKey = async (): Promise<void> => {
    const key = this.keyInput.trim();
    if (!key || this.savingKey) return;
    if (!this.draft.providerId.trim()) {
      this.keyMessage = { ok: false, text: 'اختر المزوّد أولاً.' };
      return;
    }
    this.savingKey = true;
    this.keyMessage = null;
    this.confirmDeleteKey = false;
    try {
      const saved = await api.assistantSaveApiKey(this.draft.providerId, key);
      if (app.locked) {
        this.keyInput = '';
        this.showKey = false;
        return;
      }
      this.keyExists = saved;
      this.keyInput = '';
      this.showKey = false;
      if (assistant.savedProviderId === this.draft.providerId) {
        assistant.hasApiKey = this.keyExists;
      }
      this.keyMessage = {
        ok: true,
        text: `تم حفظ المفتاح في ${app.isAndroid ? 'Android Keystore' : 'Windows Credential Manager'}.`,
      };
      app.toast('success', 'تم حفظ مفتاح API.');
    } catch (e) {
      if (!app.locked) this.keyMessage = { ok: false, text: toApiError(e).message };
    } finally {
      this.savingKey = false;
    }
  };

  deleteKey = async (): Promise<void> => {
    if (this.savingKey) return;
    this.savingKey = true;
    this.keyMessage = null;
    try {
      const saved = await api.assistantDeleteApiKey(this.draft.providerId);
      if (app.locked) return;
      this.keyExists = saved;
      if (assistant.savedProviderId === this.draft.providerId) {
        assistant.hasApiKey = this.keyExists;
      }
      this.confirmDeleteKey = false;
      this.keyMessage = { ok: true, text: 'تم حذف المفتاح من هذا الجهاز.' };
      app.toast('success', 'تم حذف المفتاح.');
    } catch (e) {
      if (!app.locked) this.keyMessage = { ok: false, text: toApiError(e).message };
    } finally {
      this.savingKey = false;
    }
  };

  testConnection = async (): Promise<void> => {
    if (this.testing || this.savingKey) return;
    this.testState = null;
    if (!this.draft.providerId.trim()) {
      this.testState = { ok: false, message: 'اختر المزوّد أولاً.', modelsCount: 0 };
      return;
    }
    const key = this.keyInput.trim();
    if (!key && !this.keyExists) {
      this.testState = {
        ok: false,
        message: 'أدخل مفتاح API أولاً (أو احفظه) ثم أعد اختبار الاتصال.',
        modelsCount: 0,
      };
      return;
    }
    this.testing = true;
    try {
      const check = await api.assistantTestConnection(this.snap(), key || null);
      if (app.locked) return;
      if (check.ok) {
        // Update only the local draft: testing must not persist the API key,
        // settings or model list. The user saves explicitly.
        if (check.models.length > 0) {
          this.draft.models = [...check.models];
          if (!this.draft.model.trim()) this.draft.model = check.models[0];
        }
        const base = check.message || 'تم الاتصال بالمزوّد بنجاح.';
        const modelsNote =
          check.models.length > 0 ? ` تم العثور على ${check.models.length} موديل.` : '';
        this.testState = {
          ok: true,
          message: `${base}${modelsNote} احفظ الإعدادات والمفتاح لتثبيت التغييرات.`,
          modelsCount: check.models.length,
        };
        app.toast('success', 'تم الاتصال بالمزوّد بنجاح.');
      } else {
        this.testState = {
          ok: false,
          message: check.message || 'فشل الاتصال بالمزوّد. تحقق من العنوان والمفتاح.',
          modelsCount: 0,
        };
      }
    } catch (e) {
      if (!app.locked) {
        this.testState = { ok: false, message: toApiError(e).message, modelsCount: 0 };
      }
    } finally {
      this.testing = false;
    }
  };

  fetchModels = async (): Promise<void> => {
    if (this.listing || this.testing) return;
    this.modelMessage = null;
    if (!this.draft.providerId.trim()) {
      this.modelMessage = { ok: false, text: 'اختر المزوّد أولاً.' };
      return;
    }
    const key = this.keyInput.trim();
    if (!key && !this.keyExists) {
      this.modelMessage = {
        ok: false,
        text: 'أدخل مفتاح API أولاً (أو احفظه) ثم اجلب قائمة الموديلات.',
      };
      return;
    }
    this.listing = true;
    try {
      const models = await api.assistantListModels(this.snap(), key || null);
      if (app.locked) return;
      // Update the draft in place; fetching models must not save settings or
      // discard unsaved edits.
      this.draft.models = [...models];
      if (models.length > 0 && !this.draft.model.trim()) this.draft.model = models[0];
      this.modelMessage = {
        ok: true,
        text:
          models.length > 0
            ? `تم جلب ${models.length} موديل من المزوّد. اختر واحداً من حقل الموديل ثم احفظ الإعدادات.`
            : 'لم يُرجع المزوّد أي موديلات؛ اكتب اسم الموديل يدوياً.',
      };
    } catch (e) {
      if (!app.locked) this.modelMessage = { ok: false, text: toApiError(e).message };
    } finally {
      this.listing = false;
    }
  };

  retryTools = (): void => {
    this.draft.supportsTools = null;
  };
}
