import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import gateScript from '../../public/webview-gate.js?raw';

type GateWindow = Window & {
  __CIT_WEBVIEW_BLOCKED__?: boolean;
  CSS?: unknown;
};

const originalCSSDescriptor = Object.getOwnPropertyDescriptor(window, 'CSS');

function setCssSupports(supports: (property: string, value: string) => boolean): void {
  Object.defineProperty(window, 'CSS', {
    configurable: true,
    writable: true,
    value: { supports },
  });
}

function runGate(): void {
  new Function(gateScript)();
}

describe('webview compatibility gate', () => {
  beforeEach(() => {
    document.body.innerHTML = '<div id="app"></div>';
    delete (window as GateWindow).__CIT_WEBVIEW_BLOCKED__;
  });

  afterEach(() => {
    if (originalCSSDescriptor) {
      Object.defineProperty(window, 'CSS', originalCSSDescriptor);
    } else {
      delete (window as GateWindow).CSS;
    }
    delete (window as GateWindow).__CIT_WEBVIEW_BLOCKED__;
    document.body.innerHTML = '';
  });

  it('leaves the page untouched when color-mix() and 100dvh are supported', () => {
    const supports = vi.fn(() => true);
    setCssSupports(supports);

    runGate();

    expect(supports).toHaveBeenCalledWith('color', 'color-mix(in srgb, red, blue)');
    expect(supports).toHaveBeenCalledWith('height', '100dvh');
    expect((window as GateWindow).__CIT_WEBVIEW_BLOCKED__).toBeUndefined();
    expect(document.getElementById('app')?.innerHTML).toBe('');
  });

  it.each([
    {
      name: 'color-mix() is unsupported',
      supports: (property: string) => property !== 'color',
    },
    {
      name: '100dvh is unsupported',
      supports: (property: string) => property !== 'height',
    },
  ])('blocks the app when $name', ({ supports }) => {
    setCssSupports(supports);

    runGate();

    expect((window as GateWindow).__CIT_WEBVIEW_BLOCKED__).toBe(true);
    const app = document.getElementById('app');
    const screen = app?.firstElementChild as HTMLElement | null;
    expect(screen).not.toBeNull();
    expect(screen?.getAttribute('dir')).toBe('rtl');
    expect(screen?.getAttribute('lang')).toBe('ar');
    const text = screen?.textContent ?? '';
    expect(text).toContain('Android System WebView');
    expect(text).toContain('Google Play');
    expect(text).toContain('تحديث');
    expect(text).toContain('أعد فتح تطبيق الطالب');
    expect(text).toContain('111');
  });

  it('blocks the app when CSS.supports is missing or throws', () => {
    Object.defineProperty(window, 'CSS', {
      configurable: true,
      writable: true,
      value: undefined,
    });
    runGate();
    expect((window as GateWindow).__CIT_WEBVIEW_BLOCKED__).toBe(true);
    expect(document.getElementById('app')?.textContent).toContain('Android System WebView');

    delete (window as GateWindow).__CIT_WEBVIEW_BLOCKED__;
    document.body.innerHTML = '<div id="app"></div>';
    setCssSupports(() => {
      throw new Error('unsupported');
    });
    runGate();
    expect((window as GateWindow).__CIT_WEBVIEW_BLOCKED__).toBe(true);
    expect(document.getElementById('app')?.textContent).toContain('Android System WebView');
  });
});
