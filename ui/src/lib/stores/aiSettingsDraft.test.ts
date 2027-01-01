import { afterEach, describe, expect, it } from 'vitest';
import { assistant, defaultAiSettings } from './assistant.svelte';
import { AiSettingsDraft, cloneSettings } from './aiSettingsDraft.svelte';

afterEach(() => {
  assistant.reset();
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
});
