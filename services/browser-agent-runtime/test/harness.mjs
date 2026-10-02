// Test harness for the browser-agent-runtime worker.
//
// Zero dependencies by design: the worker ships under `env_clear()`
// (runtime.rs:78) and `package.json` `dependencies` must stay `{}`. Everything
// here uses only `node:test` / `node:assert` / Node built-ins.
//
// Two things live here:
//
//   1. `createFakeCdp()` — a scripted CDP double. Records every call so tests can
//      assert the *exact* CDP sequence an action produces (Phase 3's rule-9 lock
//      depends on this), and can drive events back so tab-lifecycle and routing
//      behaviour is testable without Chromium.
//
//   2. `loadModule()` — imports a worker module with injected globals. ESM has
//      no dependency injection, so the only lever is to install the globals
//      before the module body evaluates. Every import is cache-busted so each
//      test gets a fresh evaluation.

import { pathToFileURL } from "node:url";

/**
 * @typedef {object} FakeCdpCall
 * @property {string} method
 * @property {Record<string, any>} params
 * @property {string | undefined} sessionId
 * @property {number} index monotonic per-send index
 */

/**
 * @typedef {object} FakeCdp
 * @property {(url: string) => Promise<void>} connect record the browser-level endpoint
 * @property {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @property {FakeCdpCall[]} calls every call, in order
 * @property {(method: string) => FakeCdpCall[]} callsFor
 * @property {() => string[]} methods called methods, in order, de-duplicated
 * @property {(method: string) => number} countOf
 * @property {(event: string, handler: (params: Record<string, any>, sessionId?: string) => void) => void} on
 * @property {(event: string, params?: Record<string, any>, sessionId?: string) => void} emit drive an event
 * @property {(method: string, response: any | ((params: Record<string, any>, sessionId?: string, i?: number) => any)) => void} setResponse add or replace a scripted response
 * @property {() => void} reset clear the call log
 * @property {() => void} close
 * @property {() => boolean} connected
 * @property {string} url the endpoint passed to `connect`
 */

/**
 * A scripted CDP double.
 *
 * `responses` maps a CDP method to either a plain result object, a function
 * `(params, sessionId, callIndex) => result`, or an `Error` to reject with. Any
 * method not present resolves to `{}` — tests that care assert on `callsFor`.
 *
 * @param {object} [options]
 * @param {Record<string, any | ((params: Record<string, any>, sessionId: string | undefined, callIndex: number) => any)>} [options.responses]
 * @returns {FakeCdp}
 */
export function createFakeCdp({ responses = {} } = {}) {
  /** @type {FakeCdpCall[]} */
  const calls = [];
  /** @type {Map<string, ((params: Record<string, any>, sessionId?: string) => void)[]>} */
  const handlers = new Map();
  /** @type {Map<string, number>} */
  const perMethodCount = new Map();
  let index = 0;
  // The double starts connected. Requiring `connect()` first would model
  // BROWSER_NOT_READY faithfully, but the real transport already asserts that
  // and it would force every orchestration test to open a session it does not
  // care about. `close()` still flips it off.
  let isConnected = true;
  /** @type {string} */
  let url = "";

  /**
   * A transport double needs a `connect`: it records the browser-level endpoint
   * the caller dialled. No socket is involved.
   * @param {string} endpoint
   */
  async function connect(endpoint) {
    url = String(endpoint);
    isConnected = true;
  }

  /**
   * @param {string} method
   * @param {any} response
   */
  function setResponse(method, response) {
    responses[method] = response;
  }

  /** @type {FakeCdp["send"]} */
  async function send(method, params = {}, sessionId = undefined) {
    if (!isConnected) throw new Error("BROWSER_NOT_READY");
    const callIndex = perMethodCount.get(method) ?? 0;
    perMethodCount.set(method, callIndex + 1);
    calls.push({ method, params, sessionId, index: index++ });

    if (!(method in responses)) return {};
    const scripted = responses[method];
    if (scripted instanceof Error) throw scripted;
    if (typeof scripted === "function") {
      const value = await scripted(params, sessionId, callIndex);
      if (value instanceof Error) throw value;
      return value ?? {};
    }
    return scripted;
  }

  return {
    connect,
    send,
    setResponse,
    calls,
    callsFor: (method) => calls.filter((c) => c.method === method),
    methods: () => [...new Set(calls.map((c) => c.method))],
    countOf: (method) => calls.filter((c) => c.method === method).length,
    on(event, handler) {
      const list = handlers.get(event) ?? [];
      list.push(handler);
      handlers.set(event, list);
    },
    emit(event, params = {}, sessionId = undefined) {
      for (const handler of handlers.get(event) ?? []) handler(params, sessionId);
    },
    reset() {
      calls.length = 0;
      perMethodCount.clear();
      index = 0;
    },
    close() {
      isConnected = false;
    },
    connected: () => isConnected,
    get url() {
      return url;
    },
  };
}

/**
 * A minimal in-memory stand-in for the browser's `WebSocket`, used by the
 * transport tests. Records sent frames and lets a test drive inbound traffic.
 */
export class FakeWebSocket {
  /** @type {FakeWebSocket | null} the most recently constructed socket */
  static last = null;

  /**
   * @param {string} url
   */
  constructor(url) {
    /** @type {string} */
    this.url = url;
    /** @type {string[]} */
    this.sent = [];
    /** @type {boolean} */
    this.closed = false;
    /** @type {Map<string, ((arg: any) => void)[]>} */
    this.listeners = new Map();
    FakeWebSocket.last = this;
  }

  /**
   * @param {string} event
   * @param {(arg: any) => void} handler
   * @param {{once?: boolean}} [options]
   */
  addEventListener(event, handler, options) {
    const list = this.listeners.get(event) ?? [];
    const wrapped = options?.once
      ? (/** @type {any} */ arg) => {
          this.removeEventListener(event, /** @type {any} */ (wrapped));
          handler(arg);
        }
      : handler;
    list.push(wrapped);
    this.listeners.set(event, list);
  }

  /**
   * @param {string} event
   * @param {(arg: any) => void} handler
   */
  removeEventListener(event, handler) {
    const list = this.listeners.get(event) ?? [];
    this.listeners.set(
      event,
      list.filter((h) => h !== handler),
    );
  }

  /** @param {string} raw */
  send(raw) {
    if (this.closed) throw new Error("FakeWebSocket: send on closed socket");
    this.sent.push(raw);
  }

  close() {
    this.closed = true;
  }

  /** @param {string} event @param {any} [arg] */
  emit(event, arg) {
    for (const handler of [...(this.listeners.get(event) ?? [])]) handler(arg);
  }

  /** Drive an inbound CDP frame, as the browser would. */
  /** @param {unknown} frame */
  receive(frame) {
    this.emit("message", { data: JSON.stringify(frame) });
  }

  /** All frames sent so far, parsed. */
  get frames() {
    return this.sent.map((raw) => JSON.parse(raw));
  }
}

/**
 * Import a worker module with `globals` installed on `globalThis` for the
 * duration of the module body's evaluation.
 *
 * ESM offers no injection point, so globals are the only lever. The import is
 * cache-busted with a query parameter so a module re-evaluates per test instead
 * of returning the previous test's instance.
 *
 * @template T
 * @param {string} specifier absolute path or file:// URL of the module
 * @param {Record<string, unknown>} [globals]
 * @returns {Promise<T>}
 */
export async function loadModule(specifier, globals = {}) {
  const previous = new Map();
  for (const [key, value] of Object.entries(globals)) {
    previous.set(key, /** @type {any} */ (globalThis)[key]);
    /** @type {any} */ (globalThis)[key] = value;
  }
  try {
    const url = specifier.startsWith("file:")
      ? specifier
      : pathToFileURL(specifier).href;
    const bust = `?t=${Date.now()}-${Math.random().toString(36).slice(2)}`;
    return /** @type {T} */ (await import(`${url}${bust}`));
  } finally {
    for (const [key, value] of previous) {
      if (value === undefined) delete /** @type {any} */ (globalThis)[key];
      else /** @type {any} */ (globalThis)[key] = value;
    }
  }
}

/** Absolute path to a file inside the worker package. */
export const SRC = new URL("../src/", import.meta.url);

/** @param {string} name */
export function srcPath(name) {
  return new URL(name, SRC).pathname.replace(/^\/([A-Za-z]:)/, "$1");
}

/** @param {string} name */
export function srcUrl(name) {
  return new URL(name, SRC).href;
}

/**
 * Assert helper: the ordered list of CDP methods a set of calls produced.
 * @param {FakeCdpCall[]} calls
 * @returns {string[]}
 */
export function sequenceOf(calls) {
  return calls.map((c) => c.method);
}
