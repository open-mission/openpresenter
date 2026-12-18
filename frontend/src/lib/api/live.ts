import type { WsMessage } from '../types';

// Um gesto escolhe um transporte. Falha depois do envio não autoriza repetição.
export function createLiveDispatcher(
  send: (message: WsMessage) => boolean,
  fail: (label: string) => void,
) {
  let pending: Promise<void> | undefined;

  async function deliver(message: WsMessage | null, url: string, label: string) {
    try {
      if (message && send(message)) return;
      const payload = message && 'payload' in message ? message.payload : undefined;
      const response = await fetch(url, {
        method: 'POST',
        headers: payload !== undefined ? { 'Content-Type': 'application/json' } : undefined,
        body: payload !== undefined ? JSON.stringify(payload) : undefined,
        signal: AbortSignal.timeout(5000),
      });
      if (!response.ok) fail(label);
    } catch {
      fail(label);
    }
  }

  return function dispatch(message: WsMessage | null, url: string, label: string) {
    const run = () => deliver(message, url, label);
    const current = pending ? pending.then(run) : run();
    pending = current;
    void current.finally(() => {
      if (pending === current) pending = undefined;
    });
    return current;
  };
}
