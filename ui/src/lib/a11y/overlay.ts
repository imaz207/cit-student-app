// Shared modal overlay behaviour: optional portal to a body-level root, focus
// trap, initial/return focus, background inertness and a single Escape stack.

export interface ModalOptions {
  onClose: () => void;
  active?: boolean;
  portal?: boolean;
  inert?: boolean;
}

interface Layer {
  element: HTMLElement;
  onClose: () => void;
  previousFocus: HTMLElement | null;
  inert: boolean;
  portal: boolean;
}

const stack: Layer[] = [];
let root: HTMLElement | null = null;
let listening = false;

function overlayRoot(): HTMLElement {
  if (root && root.isConnected) return root;
  root = document.getElementById('cit-overlay-root');
  if (!root) {
    root = document.createElement('div');
    root.id = 'cit-overlay-root';
    document.body.appendChild(root);
  }
  return root;
}

function focusable(element: HTMLElement): HTMLElement[] {
  const selector = [
    'a[href]',
    'button:not([disabled])',
    'input:not([disabled]):not([type="hidden"])',
    'select:not([disabled])',
    'textarea:not([disabled])',
    '[tabindex]:not([tabindex="-1"])',
  ].join(',');
  return Array.from(element.querySelectorAll<HTMLElement>(selector)).filter(
    (el) => !el.hasAttribute('inert') && el.getAttribute('aria-hidden') !== 'true',
  );
}

function syncInert(): void {
  const top = stack[stack.length - 1];
  const activeRoot = top?.portal ? overlayRoot() : null;
  for (const child of Array.from(document.body.children)) {
    if (!(child instanceof HTMLElement)) continue;
    if (activeRoot && child === activeRoot) continue;
    child.inert = !!top?.inert;
  }
  if (activeRoot) {
    for (const child of Array.from(activeRoot.children)) {
      if (!(child instanceof HTMLElement)) continue;
      child.inert = !!top?.inert && child !== top?.element;
    }
  }
}

function focusInitial(layer: Layer): void {
  if (stack[stack.length - 1] !== layer) return;
  const target =
    layer.element.querySelector<HTMLElement>('[data-autofocus]') ?? focusable(layer.element)[0];
  if (target) {
    target.focus();
  } else {
    if (!layer.element.hasAttribute('tabindex')) layer.element.setAttribute('tabindex', '-1');
    layer.element.focus();
  }
}

function onKeydown(e: KeyboardEvent): void {
  const top = stack[stack.length - 1];
  if (!top) return;
  if (e.key === 'Escape') {
    e.preventDefault();
    e.stopPropagation();
    top.onClose();
    return;
  }
  if (e.key !== 'Tab') return;
  const items = focusable(top.element);
  if (items.length === 0) {
    e.preventDefault();
    if (!top.element.hasAttribute('tabindex')) top.element.setAttribute('tabindex', '-1');
    top.element.focus();
    return;
  }
  const first = items[0];
  const last = items[items.length - 1];
  const active = document.activeElement as HTMLElement | null;
  const inside = !!active && top.element.contains(active);
  if (e.shiftKey) {
    if (!inside || active === first) {
      e.preventDefault();
      last.focus();
    }
  } else if (!inside || active === last) {
    e.preventDefault();
    first.focus();
  }
}

function ensureListener(): void {
  if (listening) return;
  document.addEventListener('keydown', onKeydown, true);
  listening = true;
}

function push(layer: Layer): void {
  ensureListener();
  stack.push(layer);
  syncInert();
  queueMicrotask(() => focusInitial(layer));
}

function pop(layer: Layer): void {
  const index = stack.lastIndexOf(layer);
  if (index < 0) return;
  stack.splice(index, 1);
  syncInert();
  if (stack.length === 0 && listening) {
    document.removeEventListener('keydown', onKeydown, true);
    listening = false;
  }
  const previous = layer.previousFocus;
  if (previous && previous.isConnected) queueMicrotask(() => previous.focus());
}

export function modalAttachment(options: ModalOptions) {
  return (node: HTMLElement) => {
    const action = modal(node, options);
    return () => action.destroy();
  };
}

export function modal(node: HTMLElement, options: ModalOptions) {
  let current = options;
  let active = false;

  function register(): void {
    if (active) return;
    active = true;
    const portal = current.portal !== false;
    if (portal) overlayRoot().appendChild(node);
    push({
      element: node,
      onClose: () => current.onClose(),
      previousFocus: document.activeElement instanceof HTMLElement ? document.activeElement : null,
      inert: current.inert !== false,
      portal,
    });
  }

  function unregister(): void {
    if (!active) return;
    active = false;
    // Find the layer created for this element. The same node is only
    // registered once at a time.
    const layer = [...stack].reverse().find((item) => item.element === node);
    if (layer) pop(layer);
  }

  if (current.active !== false) register();

  return {
    update(next: ModalOptions) {
      current = next;
      if (next.active === false) unregister();
      else register();
    },
    destroy() {
      unregister();
    },
  };
}
