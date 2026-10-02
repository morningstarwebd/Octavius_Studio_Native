// Browser-level CDP transport.
//
// Replaces `cdp.mjs` (deleted in C11). Three things change, and each one fixes a
// numbered defect from the plan:
//
//   1. **One browser-level socket, many sessions.** `cdp.mjs` welded one
//      WebSocket to `pages[0]` forever and accepted a `sessionId` parameter that
//      it wrote onto the outgoing message but that *no caller ever passed*
//      (D1). `Accessibility.getFullAXTree` is scoped to a page target, so on a
//      single-target socket tab 2+ can never be read at all — which is why
//      Phase 1 exists. This transport connects to the **browser** endpoint from
//      `/json/version` and multiplexes per-target `sessionId`s over it.
//   2. **Events routed by `sessionId`.** `cdp.mjs:21` funnelled every event into
//      one handler regardless of which tab produced it, so a navigation in tab 3
//      bumped tab 1's page state.
//   3. **Timeouts and diagnostics.** A CDP call that never answers used to hang
//      the request forever (D9), and there was no record of what the browser had
//      actually said (D8 / §153).
//
// This layer holds no model, no planner and no conversation (§0.D.2). It is a
// deterministic message pipe and nothing else.

/**
 * One CDP frame. Declared here rather than imported from `cdp.mjs`, which this
 * module replaces and C11 deletes.
 * @typedef {object} CdpMessage
 * @property {number} [id] present on a response, absent on an event
 * @property {string} [method] present on both
 * @property {Record<string, any> | undefined} [params]
 * @property {string} [sessionId] the per-target session
 * @property {{message?: string, data?: string}} [error]
 * @property {Record<string, any>} [result]
 */

/** @typedef {(params: Record<string, any>, sessionId?: string) => void} CdpEventHandler */

/** @typedef {Record<string, number>} MethodTimeouts */

/** Default per-call timeout, unchanged from `cdp.mjs`. */
export const DEFAULT_TIMEOUT_MS = 15000;

/** How many frames the diagnostics ring buffer keeps. */
export const DIAGNOSTICS_LIMIT = 200;

/**
 * Keys whose values are replaced before a frame enters the diagnostics buffer.
 *
 * A redacted ring buffer is still a log that a human will paste into a bug
 * report, so the obvious secret-bearing keys go. This is best-effort hygiene
 * for *diagnostics*, not a security boundary — the transport never writes
 * anything to disk or over the network.
 */
const REDACTED_KEYS = new Set([
  "value", "text", "password", "newpassword", "currentpassword", "onetimecode",
  "token", "accesstoken", "refreshtoken", "authorization", "auth", "secret",
  "cookie", "cookies", "setcookie", "sessionid", "apikey", "credentials",
  "otp", "cvv", "cvc", "cardnumber", "securitycode",
]);

/** @type {CdpMessage} */
const EMPTY = {};

/**
 * A browser-level CDP transport.
 *
 * @param {object} [options]
 * @param {MethodTimeouts} [options.methodTimeouts] per-method timeout overrides
 * @param {number} [options.defaultTimeoutMs]
 * @param {number} [options.diagnosticsLimit]
 * @param {typeof WebSocket} [options.webSocketImpl] injectable socket, for tests
 * @returns {{
 *   connect: (webSocketDebuggerUrl: string, handlers?: {onEvent?: CdpEventHandler}) => Promise<void>,
 *   send: (method: string, params?: Record<string, any>, sessionId?: string, options?: {timeoutMs?: number}) => Promise<Record<string, any>>,
 *   on: (method: string, handler: CdpEventHandler) => void,
 *   close: (code?: number, reason?: string) => void,
 *   connected: () => boolean,
 *   diagnostics: () => Array<{at: number, direction: string, frame: CdpMessage}>,
 * }}
 */
export function createTransport({
  methodTimeouts = {},
  defaultTimeoutMs = DEFAULT_TIMEOUT_MS,
  diagnosticsLimit = DIAGNOSTICS_LIMIT,
  webSocketImpl,
} = {}) {
  /**
   * Resolved at CONNECT time, not import time, so a test can inject a fake
   * without having to mutate a global that the module captured earlier.
   * @returns {typeof WebSocket}
   */
  const SocketCtor = () => webSocketImpl ?? /** @type {typeof WebSocket} */ (globalThis.WebSocket);

  /** @type {WebSocket | null} */
  let socket = null;
  let nextId = 1;
  /** Monotonic frame counter so a desynced stream is detectable (C9). */
  let seq = 0;

  /** @type {Map<number, {resolve: (v: Record<string, any>) => void, reject: (e: Error) => void, timer: ReturnType<typeof setTimeout>, method: string}>} */
  const pending = new Map();
  /** @type {Map<string, CdpEventHandler[]>} */
  const handlers = new Map();
  /** @type {Array<{at: number, direction: string, frame: CdpMessage}>} */
  const ring = [];

  /**
   * @param {string} direction
   * @param {CdpMessage} frame
   */
  function record(direction, frame) {
    ring.push({ at: seq++, direction, frame: redact(frame) });
    if (ring.length > diagnosticsLimit) ring.splice(0, ring.length - diagnosticsLimit);
  }

  /**
   * Every outbound frame is redacted before it is recorded. Only *responses* and
   * *events* are recorded; the redactor walks `params`/`result` recursively.
   * @param {CdpMessage} frame
   * @returns {CdpMessage}
   */
  function redact(frame) {
    /** @param {unknown} value @param {number} depth @returns {unknown} */
    const walk = (value, depth) => {
      if (depth > 6) return "[depth]";
      if (Array.isArray(value)) return value.map((entry) => walk(entry, depth + 1));
      if (value && typeof value === "object") {
        /** @type {Record<string, unknown>} */
        const out = {};
        for (const [key, entry] of Object.entries(value)) {
          out[key] = REDACTED_KEYS.has(key.toLowerCase()) ? "[redacted]" : walk(entry, depth + 1);
        }
        return out;
      }
      return value;
    };
    /** @type {Record<string, any>} */
    const copy = { ...frame };
    if (copy.params) copy.params = walk(copy.params, 0);
    if (copy.result) copy.result = walk(copy.result, 0);
    return copy;
  }

  /**
   * @param {CdpMessage} message
   */
  function dispatch(message) {
    if (typeof message.id === "number") {
      const entry = pending.get(message.id);
      if (!entry) return; // an id we never issued, or already settled
      pending.delete(message.id);
      clearTimeout(entry.timer);
      if (message.error) {
        const detail = message.error.message ?? "BROWSER_PROTOCOL_ERROR";
        entry.reject(new Error(`${entry.method}: ${detail}`));
      } else {
        entry.resolve(message.result ?? EMPTY);
      }
      return;
    }
    // An event. Route it to the handlers registered for its method, passing the
    // sessionId so a caller can tell which tab produced it. A `"*"` handler
    // receives every event, which is what `connect({onEvent})` installs.
    const params = message.params ?? {};
    const sessionId = message.sessionId;
    const specific = handlers.get(String(message.method));
    const wildcard = handlers.get("*");
    if (specific) for (const handler of [...specific]) handler(params, sessionId);
    if (wildcard) for (const handler of [...wildcard]) handler(params, sessionId);
  }

  /**
   * @param {string} raw
   */
  function onMessage(raw) {
    /** @type {CdpMessage} */
    let message;
    try {
      message = JSON.parse(raw);
    } catch {
      return; // a truncated frame is not fatal; the pending call will time out
    }
    if (typeof message.id === "number") record("in", { id: message.id, result: message.result, error: message.error });
    else record("in", message);
    dispatch(message);
  }

  /**
   * Connect to the **browser-level** endpoint.
   *
   * @param {string} webSocketDebuggerUrl from `/json/version`, e.g. `ws://127.0.0.1:PORT/devtools/browser/<id>`
   * @param {{onEvent?: CdpEventHandler}} [handlers_] `onEvent` is registered as a `"*"` handler
   */
  async function connect(webSocketDebuggerUrl, handlers_ = {}) {
    if (socket) close(1000, "reconnect");
    socket = new (SocketCtor())(webSocketDebuggerUrl);
    socket.addEventListener("message", (event) => onMessage(String(event.data)));
    await new Promise((resolve, reject) => {
      socket?.addEventListener("open", () => resolve(undefined), { once: true });
      socket?.addEventListener("error", () => reject(new Error("BROWSER_NOT_READY")), {
        once: true,
      });
    });
    if (handlers_.onEvent) on("*", handlers_.onEvent);
  }

  /**
   * @param {string} method
   * @param {Record<string, any>} [params]
   * @param {string} [sessionId] the per-target session, from `Target.attachToTarget`
   * @param {{timeoutMs?: number}} [options]
   * @returns {Promise<Record<string, any>>}
   */
  function send(method, params = {}, sessionId = undefined, options = {}) {
    if (!socket) return Promise.reject(new Error("BROWSER_NOT_READY"));
    const id = nextId++;
    const timeoutMs = options.timeoutMs ?? methodTimeouts[method] ?? defaultTimeoutMs;
    /** @type {CdpMessage} */
    const message = { id, method, params };
    if (sessionId) message.sessionId = sessionId;
    return new Promise((resolve, reject) => {
      pending.set(id, {
        resolve,
        reject,
        method,
        timer: setTimeout(() => {
          pending.delete(id);
          reject(new Error(`${method}: ACTION_TIMEOUT`));
        }, timeoutMs),
      });
      record("out", message);
      try {
        socket?.send(JSON.stringify(message));
      } catch (error) {
        pending.delete(id);
        reject(error instanceof Error ? error : new Error(String(error)));
      }
    });
  }

  /**
   * @param {string} method a CDP method name, or `"*"` for every event
   * @param {CdpEventHandler} handler
   */
  function on(method, handler) {
    const list = handlers.get(method) ?? [];
    list.push(handler);
    handlers.set(method, list);
  }

  /**
   * @param {number} [code]
   * @param {string} [reason]
   */
  function close(code, reason) {
    for (const [id, entry] of pending) {
      clearTimeout(entry.timer);
      entry.reject(new Error(`${entry.method}: BROWSER_SESSION_CLOSED`));
      pending.delete(id);
    }
    try {
      socket?.close(code, reason);
    } catch {
      /* already closed or never opened */
    }
    socket = null;
  }

  function connected() {
    return !!socket;
  }

  /** @returns {Array<{at: number, direction: string, frame: CdpMessage}>} a copy */
  function diagnostics() {
    return ring.slice();
  }

  return { connect, send, on, close, connected, diagnostics };
}
