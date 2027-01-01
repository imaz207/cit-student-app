import { describe, expect, it, vi } from 'vitest';
import { render, waitFor } from '@testing-library/svelte';
import AssistantHistoryPopover from './AssistantHistoryPopover.svelte';

describe('AssistantHistoryPopover', () => {
  it('moves focus into the dialog and exposes a named dialog', async () => {
    const { getByRole } = render(AssistantHistoryPopover, {
      props: {
        convs: [
          {
            id: 'c1',
            accountId: 'a1',
            title: 'محادثة',
            createdAt: 0,
            updatedAt: 0,
          },
        ],
        currentId: null,
        streaming: false,
        confirmId: null,
        onNew: vi.fn(),
        onOpen: vi.fn(),
        onConfirm: vi.fn(),
        onCancel: vi.fn(),
        onDelete: vi.fn(),
      },
    });

    const dialog = getByRole('dialog', { name: 'المحادثات' });
    expect(dialog).toHaveAttribute('id', 'assistant-history-pop');
    await waitFor(() => {
      expect(dialog.contains(document.activeElement)).toBe(true);
    });
  });
});
