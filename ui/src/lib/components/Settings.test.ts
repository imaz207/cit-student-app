import { afterEach, describe, expect, it } from 'vitest';
import { render, waitFor } from '@testing-library/svelte';
import { setInvokeHandler } from '../../test/tauri';
import { app } from '../stores/app.svelte';
import { assistant, defaultAiSettings } from '../stores/assistant.svelte';
import Settings from './Settings.svelte';

afterEach(() => {
  app.lockLocal();
  app.locked = false;
  assistant.reset();
});

describe('Settings component composition', () => {
  it('mounts the extracted assistant, reminders and PIN sections with the main page', async () => {
    setInvokeHandler((cmd) => {
      switch (cmd) {
        case 'assistant_state':
          return { settings: defaultAiSettings(), hasApiKey: false, presets: [] };
        case 'reminders_settings_get':
          return {
            enabled: false,
            lectures: true,
            exams: true,
            announcements: true,
            changes: true,
            autostart: false,
          };
        case 'security_status':
          return { hasPin: false, locked: false };
        default:
          throw new Error(`Unexpected command: ${cmd}`);
      }
    });

    const { container } = render(Settings);
    await waitFor(() => {
      expect(container.querySelectorAll('section.settings-section')).toHaveLength(7);
    });
    await waitFor(() => {
      expect(container.querySelectorAll('input[type="checkbox"]').length).toBeGreaterThanOrEqual(6);
    });
  });
});
