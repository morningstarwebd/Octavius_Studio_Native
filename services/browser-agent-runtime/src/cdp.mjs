// CDP transport: single WebSocket to the active page target plus Target-scoped
// calls for tab management. Agent X never touches this directly — it goes
// through BrowserUsePiAdapter (adapter.mjs) via the stdio protocol in index.mjs.
export function createCdp() {
  let socket = null;
  let nextId = 1;
  const pending = new Map();

  function onMessage(raw, events) {
    let message;
    try { message = JSON.parse(raw); } catch { return; }
    if (message.id) {
      const entry = pending.get(message.id);
      if (!entry) return;
      pending.delete(message.id);
      clearTimeout(entry.timer);
      if (message.error) entry.reject(new Error(message.error.message ?? "BROWSER_PROTOCOL_ERROR"));
      else entry.resolve(message.result ?? {});
      return;
    }
    events?.(message);
  }

  async function connect(webSocketDebuggerUrl, onEvent) {
    socket = new WebSocket(webSocketDebuggerUrl);
    socket.addEventListener("message", (event) => onMessage(String(event.data), onEvent));
    await new Promise((resolve, reject) => {
      socket.addEventListener("open", resolve, { once: true });
      socket.addEventListener("error", reject, { once: true });
    });
  }

  function send(method, params = {}, sessionId = undefined) {
    if (!socket) return Promise.reject(new Error("BROWSER_NOT_READY"));
    const id = nextId++;
    const message = { id, method, params };
    if (sessionId) message.sessionId = sessionId;
    return new Promise((resolve, reject) => {
      pending.set(id, {
        resolve, reject,
        timer: setTimeout(() => { pending.delete(id); reject(new Error("ACTION_TIMEOUT")); }, 15000),
      });
      socket.send(JSON.stringify(message));
    });
  }

  function close() { try { socket?.close(); } catch {} socket = null; }
  function connected() { return !!socket; }

  return { connect, send, close, connected };
}
