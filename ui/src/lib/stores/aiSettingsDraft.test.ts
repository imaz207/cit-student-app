import { afterEach, describe, expect, it, vi } from 'vitest';
import { api } from '../api';
import { assistant, defaultAiSettings } from './assistant.svelte';
import { AiSettingsDraft, cloneSettings } from './aiSettingsDraft.svelte';

afterEach(() => {
  assistant.reset();
  vi.restoreAllMocks();
});

describe('AiSettingsDraft', () => {
  it('clones settings without sharing the models array', () => {
    const source = defaultAiSettings();
    source.models = ['m1'];
    const copy = cloneSettings(source);
    copy.models.push('m2');
    expect(source.models).toEqual(['m1']);
    expect(copy.redactPersonal).toBe(true);
    expect(copy.includeContact).toBe(false);
  });

  it('tracks dirty changes and restores the saved baseline on discard', () => {
    assistant.settings = defaultAiSettings();
    const draft = new AiSettingsDraft();
    draft.syncFromSaved();
    expect(draft.dirty).toBe(false);

    draft.draft.customInstructions = 'تعليمات';
    expect(draft.dirty).toBe(true);
    draft.discardChanges();
    expect(draft.dirty).toBe(false);
    expect(draft.draft.customInstructions).toBe('');
  });

  it('supports keyboard navigation in the model picker and restores trigger focus', async () => {
    assistant.reset();
    const draft = new AiSettingsDraft();
    draft.syncFromSaved();
    draft.draft.models = ['alpha', 'beta', 'gamma'];
    draft.draft.model = 'beta';

    const trigger = document.createElement('button');
    document.body.appendChild(trigger);
    draft.modelTrigger = trigger;

    draft.toggleModelPicker();
    expect(draft.modelPickerOpen).toBe(true);
    expect(draft.activeModelIndex).toBe(1);

    const key = (k: string) => new KeyboardEvent('keydown', { key: k, cancelable: true });
    const down = key('ArrowDown');
    draft.onModelSearchKeydown(down);
    expect(down.defaultPrevented).toBe(true);
    expect(draft.activeModelIndex).toBe(2);
    expect(draft.activeModelId).toBe('model-opt-2');

    draft.onModelSearchKeydown(key('ArrowDown'));
    expect(draft.activeModelIndex).toBe(0);
    draft.onModelSearchKeydown(key('ArrowUp'));
    expect(draft.activeModelIndex).toBe(2);

    draft.modelQuery = 'ga';
    expect(draft.filteredModels).toEqual(['gamma']);
    draft.activeModelIndex = 0;
    draft.onModelSearchKeydown(key('Enter'));
    expect(draft.draft.model).toBe('gamma');
    expect(draft.modelPickerOpen).toBe(false);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(document.activeElement).toBe(trigger);

    draft.toggleModelPicker();
    draft.onModelSearchKeydown(key('Escape'));
    expect(draft.modelPickerOpen).toBe(false);
    trigger.remove();
  });

  it('closes the model picker on outside click but keeps it open for inside clicks', () => {
    const draft = new AiSettingsDraft();
    draft.syncFromSaved();
    const picker = document.createElement('div');
    picker.className = 'model-picker';
    const inside = document.createElement('button');
    picker.appendChild(inside);
    const outside = document.createElement('button');
    document.body.append(picker, outside);

    draft.toggleModelPicker();
    draft.onWindowClick({ target: inside } as unknown as MouseEvent);
    expect(draft.modelPickerOpen).toBe(true);

    draft.onWindowClick({ target: outside } as unknown as MouseEvent);
    expect(draft.modelPickerOpen).toBe(false);
    picker.remove();
    outside.remove();
  });

  it('rechecks a stored key after its provider response became stale', async () => {
    assistant.settings = defaultAiSettings();
    const draft = new AiSettingsDraft();
    draft.loaded = true;
    draft.draft.providerId = 'p1';

    let resolveFirst!: (value: boolean) => void;
    const first = new Promise<boolean>((resolve) => {
      resolveFirst = resolve;
    });
    const spy = vi.spyOn(api, 'assistantHasApiKey')
      .mockReturnValueOnce(first)
      .mockResolvedValueOnce(true);

    draft.checkStoredKey();
    expect(spy).toHaveBeenCalledWith('p1');
    draft.draft.providerId = 'p2';
    resolveFirst(true);
    await first;
    await Promise.resolve();
    expect(draft.keyExists).toBe(false);

    draft.draft.providerId = 'p1';
    draft.checkStoredKey();
    await Promise.resolve();
    await Promise.resolve();
    expect(spy).toHaveBeenCalledTimes(2);
    expect(draft.keyExists).toBe(true);
  });
});
