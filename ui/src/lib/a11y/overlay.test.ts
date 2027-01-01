import { afterEach, describe, expect, it, vi } from 'vitest';
import { modal } from './overlay';

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

afterEach(() => {
  document.body.innerHTML = '';
  document.getElementById('cit-overlay-root')?.remove();
});

function setup() {
  const app = document.createElement('div');
  app.id = 'app';
  const trigger = document.createElement('button');
  trigger.textContent = 'open';
  app.appendChild(trigger);
  document.body.appendChild(app);
  trigger.focus();

  const overlay = document.createElement('div');
  const first = document.createElement('button');
  first.textContent = 'first';
  const last = document.createElement('button');
  last.textContent = 'last';
  overlay.append(first, last);
  document.body.appendChild(overlay);
  return { app, trigger, overlay, first, last };
}

describe('modal overlay action', () => {
  it('portals, focuses, traps Tab and restores focus on close', async () => {
    const { app, trigger, overlay, first, last } = setup();
    const onClose = vi.fn();
    const action = modal(overlay, { onClose });
    await flush();

    expect(document.getElementById('cit-overlay-root')?.contains(overlay)).toBe(true);
    expect(app.inert).toBe(true);
    expect(document.activeElement).toBe(first);

    last.focus();
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true }));
    expect(document.activeElement).toBe(first);

    first.focus();
    document.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true }),
    );
    expect(document.activeElement).toBe(last);

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    expect(onClose).toHaveBeenCalledTimes(1);

    action.destroy();
    await flush();
    expect(document.activeElement).toBe(trigger);
    expect(app.inert).toBe(false);
  });

  it('closes only the topmost layer on Escape', async () => {
    const { overlay } = setup();
    const bottomClose = vi.fn();
    const topClose = vi.fn();
    const bottom = modal(overlay, { onClose: bottomClose });

    const top = document.createElement('div');
    const button = document.createElement('button');
    button.textContent = 'top';
    top.appendChild(button);
    document.body.appendChild(top);
    const topAction = modal(top, { onClose: topClose });
    await flush();

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    expect(topClose).toHaveBeenCalledTimes(1);
    expect(bottomClose).not.toHaveBeenCalled();

    topAction.destroy();
    bottom.destroy();
  });
});
