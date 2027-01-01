import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import AssistantMessage from './AssistantMessage.svelte';

describe('AssistantMessage', () => {
  it('renders assistant markdown safely', () => {
    const { container } = render(AssistantMessage, {
      props: {
        item: {
          kind: 'assistant',
          id: 'a1',
          content: '**مهم** [رابط](https://example.com)',
          streaming: false,
        },
      },
    });
    expect(container.querySelector('strong')?.textContent).toBe('مهم');
    expect(container.querySelector('a')).toBeNull();
    expect(container.querySelector('.md-link')).toBeTruthy();
  });

  it('shows tool state and error message', () => {
    render(AssistantMessage, {
      props: {
        item: {
          kind: 'tool',
          id: 't1',
          name: 'get_exams',
          label: 'مواعيد الامتحانات',
          status: 'done',
          summary: 'تم',
        },
      },
    });
    expect(screen.getByText('مواعيد الامتحانات')).toBeInTheDocument();
    expect(screen.getByText('تم')).toBeInTheDocument();
  });
});
