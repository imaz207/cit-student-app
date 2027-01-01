// Shared Tauri mock for frontend tests. The setup file wires these handlers into
// the real module specifiers, so tests never need a Tauri runtime.

type InvokeHandler = (cmd: string, args?: Record<string, unknown>) => unknown;
type EventHandler = (event: { payload: unknown }) => void;

let invokeHandler: InvokeHandler = (cmd) => {
  throw new Error(`Unhandled Tauri command in test: ${cmd}`);
};

const eventListeners = new Map<string, Set<EventHandler>>();

export function setInvokeHandler(handler: InvokeHandler): void {
  invokeHandler = handler;
}

export function resetTauriMock(): void {
  eventListeners.clear();
  invokeHandler = (cmd) => {
    throw new Error(`Unhandled Tauri command in test: ${cmd}`);
  };
}

export async function invokeMock<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return (await invokeHandler(cmd, args)) as T;
}

export async function listenMock<T>(
  event: string,
  handler: (event: { payload: T }) => void,
): Promise<() => void> {
  let set = eventListeners.get(event);
  if (!set) {
    set = new Set();
    eventListeners.set(event, set);
  }
  const wrapped = handler as EventHandler;
  set.add(wrapped);
  return () => {
    set?.delete(wrapped);
  };
}

export function emitTauriEvent(event: string, payload: unknown): void {
  const set = eventListeners.get(event);
  if (!set) return;
  for (const handler of [...set]) handler({ payload });
}
