// CdpBrowserAdapter — the ONLY browser-operation layer for Agent X.
//
// Agent X (ToolLoopAgent) decides *what* to do; this adapter does *how*:
// navigation, observation, click/type/press/scroll, tabs, downloads,
// takeover. It holds no model, no planner, no conversation and no editor
// access. It speaks CDP on one side and the Octavius stdio protocol on the
// other (see index.mjs).
//
// §0.D.2: there is no external browser-automation library, npm package or
// service here - this is our own deterministic CDP layer. The class used to be
// named after one, which was history rather than dependency but read as a
// dependency to anyone who did not already know; it is named for what it
// actually is. `dependencies` in package.json stays `{}`, and the C43 contract
// test asserts no model/network import exists under perception/, actions/ or
// session/.
import { createTransport } from "./cdp/transport.mjs";
import { createTargetManager } from "./cdp/targets.mjs";
import {
  SCRAPER_SOURCE,
  buildObservation,
  detectAuthState,
  sanitizeElementId,
} from "./observe.mjs";
import { perceive, validatePerceptionRequest } from "./perception/index.mjs";
import { createRefRegistry, fingerprintOf } from "./perception/refs.mjs";
import * as actions from "./actions/act.mjs";
import * as drag from "./actions/drag.mjs";
import * as forms from "./actions/forms.mjs";
import { resolveRef } from "./actions/resolve.mjs";
import { settle } from "./actions/settle.mjs";
import { verifyPostcondition } from "./actions/verify.mjs";
import { captureLinks, toFrozenShape } from "./perception/links.mjs";
import { captureSource } from "./perception/source.mjs";

/**
 * The read surface `actions/forms.mjs` needs for one tab.
 *
 * Read-only on purpose: a form control's state is read from the AX tree and the
 * DOM's own properties, never inferred from what the action hoped it did.
 *
 * @param {any} adapter
 * @param {any} tab
 * @returns {any}
 */
function formsCtx(adapter, tab) {
  return {
    send: adapter.transport.send.bind(adapter.transport),
    sessionId: tab.sessionId,
    readState: async (/** @type {number} */ backendNodeId) =>
      adapter.readControlState(backendNodeId, tab),
    readRange: async (/** @type {number} */ backendNodeId) =>
      adapter.readControlRange(backendNodeId, tab),
    readOptions: async (/** @type {number} */ backendNodeId) =>
      adapter.readControlOptions(backendNodeId, tab),
    callFunctionOn: async (/** @type {string} */ expression, /** @type {number} */ backendNodeId, /** @type {any} */ ...values) =>
      adapter.callOnNode(expression, backendNodeId, tab, ...values),
  };
}

/** @typedef {import("./observe.mjs").Observation} Observation */
/** @typedef {import("./observe.mjs").ScrapedElement} ScrapedElement */
/** @typedef {import("./observe.mjs").PageLink} PageLink */
/** @typedef {import("./cdp/targets.mjs").TabState} TabState */

/** An `Error` that may carry a machine-readable `code` for the protocol frame. */
/** @typedef {Error & {code?: string}} CodedError */

/**
 * Parse a CDP `attributes` array into a name→value map.
 *
 * CDP returns attributes FLAT (`["id","colour","name","colour"]`), not as
 * pairs. Destructuring the flat array (`for (const [n, v] of attrs)`)
 * iterates its STRINGS and splits each into characters — every lookup then
 * misses, so `disabled`, `type`, `value` and option lists silently read as
 * absent. Checkboxes could never verify, sliders read 0, and selects had no
 * options. Step by two.
 *
 * @param {any} node a `DOM.describeNode` node
 * @returns {Map<string, string>}
 */
function flatAttributes(node) {
  const map = new Map();
  const attrs = node?.attributes ?? [];
  for (let i = 0; i + 1 < attrs.length; i += 2) {
    map.set(String(attrs[i]), String(attrs[i + 1]));
  }
  return map;
}

/** One entry of Chromium's `/json/version`. */
/** @typedef {{webSocketDebuggerUrl: string, [key: string]: unknown}} BrowserVersion */

/**
 * @typedef {object} SessionInfo
 * @property {string} sessionId
 * @property {string} surfaceId
 * @property {string} [profileId]
 * @property {string} [downloadPath]
 */

/**
 * One browser tab as the adapter tracks it.
 *
 * `pageState` is the ref epoch: every navigation bumps it and every ref dies
 * with it (§5.1). `targetId`/`sessionId` are the live CDP identity — a tab is
 * only usable when both the target manager and the browser agree it is alive.
 *
 * @typedef {object} TabRecord
 * @property {string} targetId
 * @property {string} sessionId
 * @property {number} pageState
 * @property {"agent" | "user"} owner
 * @property {Observation | null} prev
 * @property {boolean} alive
 */

/**
 * @typedef {object} ScrapedPage
 * @property {string} url
 * @property {string} origin
 * @property {string} title
 * @property {string} readyState
 * @property {string} text
 * @property {boolean} hasPasswordField
 * @property {ScrapedElement[]} elements
 */

/**
 * @typedef {object} DownloadRecord
 * @property {string} id
 * @property {string} filename
 * @property {string} status
 * @property {string | null} url
 * @property {string | null} [path]
 * @property {string} [requestedFilename]
 */

/**
 * The keyboard fence moved to `actions/act.mjs` (C18), where it mirrors
 * `chord_policy.rs` and is asserted equal by `test/actions-act-chords.test.mjs`.
 *
 * The `Set` that used to live here had eleven entries and no chords, so it was
 * NARROWER than the Rust allow-list: `Space` and `F1`-`F12` were permitted by
 * Rust and refused by the worker. Two fences, two answers, for the same key.
 * It is re-exported only so existing importers keep compiling.
 */
export { PRESS_ALLOWLIST, MAX_SCROLL_DELTA } from "./actions/act.mjs";

/**
 * An error carrying a wire code, so `index.mjs` can distinguish
 * `STALE_PAGE` from `ELEMENT_NOT_FOUND` from `TAB_NOT_FOUND` instead of
 * reporting every failure as one opaque string.
 *
 * @param {string} code
 * @param {string} message
 * @returns {CodedError}
 */
function codedError(code, message) {
  const error = /** @type {CodedError} */ (new Error(message));
  error.code = code;
  return error;
}

/** CDP domains enabled on EVERY attached tab session. */
const SESSION_DOMAINS = ["Page", "Runtime", "DOM", "Accessibility", "Network"];

/**
 * @param {unknown} url
 * @returns {string} the validated URL
 * @throws {Error} NAVIGATION_FAILED | NAVIGATION_BLOCKED
 */
export function assertTopLevelUrl(url) {
  const value = String(url ?? "").trim();
  let parsed;
  try { parsed = new URL(value); } catch { throw new Error("NAVIGATION_FAILED"); }
  const host = parsed.hostname.toLowerCase().replace(/^\[|\]$/g, "");

  // Loopback is allowed, and only loopback.
  //
  // It used to be blocked outright, alongside the private ranges — which
  // contradicted `runtime.rs::assert_top_level_url`, whose own list *permits*
  // localhost and 127.x precisely so the CDP channel and a local fixture work.
  // The two halves of one boundary disagreed, and the worker half was stricter,
  // so the E2E fixture site could not be driven at all: every navigate returned
  // NAVIGATION_BLOCKED before a byte moved.
  //
  // Allowing it is safe on the merits, not just for convenience: loopback is
  // unreachable from the network, so it is the one host that cannot be an SSRF
  // pivot. `http:` is permitted here *only* for loopback — everything else still
  // has to be https, so this does not weaken the rule it looks like weakening.
  const isLoopback = host === "localhost" || host === "ip6-localhost" || host === "::1" || /^127\./.test(host);
  if (isLoopback) {
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      throw new Error("NAVIGATION_BLOCKED");
    }
    return value;
  }

  if (parsed.protocol !== "https:") throw new Error("NAVIGATION_BLOCKED");
  if (["0.0.0.0"].includes(host)) throw new Error("NAVIGATION_BLOCKED");
  if (/^(10|192\.168|169\.254)\./.test(host)) throw new Error("NAVIGATION_BLOCKED");
  if (/^172\.(1[6-9]|2\d|3[01])\./.test(host)) throw new Error("NAVIGATION_BLOCKED");
  if (/^(javascript|file|data|blob):/i.test(value)) throw new Error("NAVIGATION_BLOCKED");
  return value;
}

export class CdpBrowserAdapter {
  constructor() {
    /** @type {ReturnType<typeof createTransport>} */
    this.transport = createTransport();
    /** @type {ReturnType<typeof createTargetManager>} */
    this.targets = createTargetManager(this.transport);
    /** @type {SessionInfo | null} */
    this.session = null;
    /** @type {Map<string, TabRecord>} tabId -> tab */
    this.tabs = new Map();
    /** @type {string | null} */
    this.activeTabId = null;
    /** @type {"agent" | "user"} */
    this.owner = "agent";
    /** @type {Map<string, DownloadRecord>} */
    this.downloads = new Map();
    /** @type {Map<string, string>} */
    this.requestToDownload = new Map();

    // --- perception state (Phase 2, C12-C16) ---------------------------
    //
    // The ref registry and the last model per tab live HERE, on the adapter,
    // rather than being created per call. Two reasons, both load-bearing:
    //
    //   1. Refs are only "state-scoped stable" if the mapping survives between
    //      two perceives of the same page. A registry built per call hands out
    //      `e0, e1, ...` every time, which is the positional scheme D3 replaced
    //      and would make every diff a false full-page change.
    //   2. The diff needs a previous model to compare against. Without a cache
    //      there is no `prev`, so `diff` is always null and the model is told
    //      nothing about what changed.
    /** @type {ReturnType<typeof createRefRegistry>} */
    this.refs = createRefRegistry();
    /** @type {Map<string, any>} tabId -> the last PageModel emitted for it */
    this.lastModelByTab = new Map();
    /**
     * In-flight request ids per session, fed by the Network domain events.
     *
     * Settling needs this, and it is tracked rather than polled because the only
     * way to know a request is in flight is to have seen it start. A poll of
     * `performance.getEntries()` reports what FINISHED, which is the opposite
     * question.
     *
     * @type {Map<string, Set<string>>}
     */
    this.inFlightBySession = new Map();
  }

  /**
   * Open a session against the **browser-level** CDP endpoint.
   *
   * Phase 1 (C8) changed this from `/json/list` + `pages[0].webSocketDebuggerUrl`
   * to `/json/version` + `webSocketDebuggerUrl`. The old form welded the socket
   * to a single page target for the life of the process, which is why
   * `Accessibility.getFullAXTree` — and therefore the whole perception engine —
   * could never read tab 2 (D1).
   *
   * @param {SessionInfo & {cdpUrl: string, downloadPath: string}} options
   * @returns {Promise<Observation>}
   */
  async openSession({ sessionId, surfaceId, profileId, cdpUrl, downloadPath }) {
    this.session = { sessionId, surfaceId, profileId, downloadPath };
    const endpoint = new URL(cdpUrl);
    const version = /** @type {BrowserVersion} */ (
      await fetch(`http://${endpoint.host}/json/version`).then((r) => r.json())
    );
    if (!version?.webSocketDebuggerUrl) throw new Error("BROWSER_NOT_READY");

    await this.transport.connect(version.webSocketDebuggerUrl);
    this.#registerEventHandlers();

    // Discovery + auto-attach + adoption of any page already open.
    const attached = await this.targets.start();
    if (!attached.length) throw new Error("BROWSER_NOT_READY");
    for (const { targetId, sessionId: targetSession } of attached) {
      const tabId = `t${this.tabs.size + 1}`;
      this.tabs.set(tabId, {
        targetId,
        sessionId: targetSession,
        pageState: 0,
        owner: "agent",
        prev: null,
        alive: true,
      });
    }
    this.activeTabId = [...this.tabs.keys()][0];

    // Domains are enabled PER SESSION, not once on the socket. A single
    // `Page.enable` on the browser socket enables nothing for page targets.
    for (const tab of this.tabs.values()) {
      await this.#enableDomains(tab);
    }
    // `Browser.setDownloadBehavior` is browser-level: it carries no sessionId.
    await this.transport.send("Browser.setDownloadBehavior", {
      behavior: "allow",
      downloadPath,
      eventsEnabled: true,
    });

    return this.observe(this.activeTabId);
  }

  /**
   * Read a form control's live state.
   *
   * Checkedness and value are IDL properties, not attributes: a real click
   * flips `checked` while the markup attribute stays put, so an
   * attribute-only read reports every clicked checkbox as still-unchecked
   * (VERIFY_FAILED on a success) and every typed field as empty. The live
   * properties are read with OUR function evaluated by the runtime — no page
   * script is involved, and attributes remain the fallback when the resolve
   * fails.
   *
   * Passwords are the exception: their value is never requested at all, only
   * its length via the AX tree. A live `.value` read would pull the secret
   * into this process, which is exactly what §102 exists to prevent.
   *
   * @param {number} backendNodeId
   * @param {TabRecord} tab
   */
  async readControlState(backendNodeId, tab) {
    const described = await this.transport.send("DOM.describeNode", { backendNodeId }, tab.sessionId);
    const node = described?.node;
    if (!node) return null;
    const attributes = flatAttributes(node);
    const type = attributes.get("type")?.toLowerCase();
    const isPassword = type === "password";
    /** @type {boolean | null} */
    let liveChecked = null;
    /** @type {string | null} */
    let liveValue = null;
    if (!isPassword) {
      try {
        const resolved = await this.transport.send("DOM.resolveNode", { backendNodeId }, tab.sessionId);
        const objectId = resolved?.object?.objectId;
        if (objectId) {
          const called = await this.transport.send(
            "Runtime.callFunctionOn",
            {
              functionDeclaration:
                "function() { return { checked: !!this.checked, value: this.value === undefined ? null : String(this.value) }; }",
              objectId,
              returnByValue: true,
            },
            tab.sessionId,
          );
          liveChecked = called?.result?.value?.checked ?? null;
          liveValue = called?.result?.value?.value ?? null;
          await this.transport.send("Runtime.releaseObject", { objectId }, tab.sessionId).catch(() => undefined);
        }
      } catch {
        // Attributes below are the fallback; a failed resolve must read as a
        // stale/unknown control, never as a throw out of a state read.
      }
    }
    return {
      checked:
        liveChecked ??
        (attributes.get("checked") !== undefined ||
          attributes.get("aria-checked") === "true"),
      disabled: attributes.get("disabled") !== undefined || attributes.get("aria-disabled") === "true",
      value: liveValue ?? String(node.value ?? attributes.get("value") ?? ""),
      // `credential` is what `verify.mjs` consults to decide whether it may
      // report a value or only a length.
      credential: isPassword ? "password" : "none",
    };
  }

  /**
   * @param {number} backendNodeId
   * @param {TabRecord} tab
   */
  async readControlRange(backendNodeId, tab) {
    const state = await this.readControlState(backendNodeId, tab);
    if (!state) return null;
    const described = await this.transport.send("DOM.describeNode", { backendNodeId }, tab.sessionId);
    const attributes = flatAttributes(described?.node);
    return {
      min: Number(attributes.get("min") ?? 0),
      max: Number(attributes.get("max") ?? 100),
      step: Number(attributes.get("step") ?? 1) || 1,
      value: Number(state.value) || 0,
    };
  }

  /**
   * @param {number} backendNodeId
   * @param {TabRecord} tab
   */
  async readControlOptions(backendNodeId, tab) {
    // Depth matters: without it `describeNode` returns the select alone and
    // every option lookup fails closed with an empty list — a native select
    // that can never be set. Depth 2 covers the option children and nothing
    // deeper, so no subtree walk pays for the whole document.
    const described = await this.transport.send("DOM.describeNode", { backendNodeId, depth: 2 }, tab.sessionId);
    const options = described?.node?.children ?? [];
    /** @type {string[]} */
    const values = [];
    for (const child of options) {
      const value = flatAttributes(child).get("value");
      if (value !== undefined) values.push(value);
    }
    return values;
  }

  /**
   * The ONE sanctioned page-side call: a native `<select>`'s value, and the
   * read-only obscured probe. `actions/forms.mjs` documents why a native popup
   * admits of no other mechanism.
   *
   * @param {string} expression
   * @param {number} backendNodeId
   * @param {TabRecord} tab
   * @param {any} [value]
   */
  async callOnNode(expression, backendNodeId, tab, ...values) {
    // `Runtime.callFunctionOn` takes an `objectId`, never a `backendNodeId` —
    // passing the id straight through fails closed with a protocol error, so
    // the native-select path this serves never worked live. Resolve first.
    const resolved = await this.transport.send("DOM.resolveNode", { backendNodeId }, tab.sessionId);
    const objectId = resolved?.object?.objectId;
    if (!objectId) {
      throw codedError("ELEMENT_NOT_FOUND", "The node is gone: it cannot be resolved to a live object.");
    }
    try {
      // The expression is a `(node, ...args) => ...` arrow: declare-and-discard
      // returns `undefined` without running it, so it must be invoked — with
      // the resolved node as its FIRST ARGUMENT, not as `this` (`.call` puts
      // the node in `this` and shifts every real argument one slot over, so
      // the arrow's `node` would bind the first value and `v` would be
      // `undefined`). A wrapper that merely contains the arrow is how this
      // call silently did nothing.
      const result = await this.transport.send(
        "Runtime.callFunctionOn",
        {
          functionDeclaration: `function (...args) { return (${expression})(this, ...args); }`,
          objectId,
          arguments: values.map((value) => ({ value: value ?? null })),
          returnByValue: true,
        },
        tab.sessionId,
      );
      return result?.result?.value;
    } finally {
      await this.transport.send("Runtime.releaseObject", { objectId }, tab.sessionId).catch(() => undefined);
    }
  }

  /**
   * @param {TabRecord} tab
   */
  async #enableDomains(tab) {
    for (const domain of SESSION_DOMAINS) {
      await this.transport.send(`${domain}.enable`, {}, tab.sessionId);
    }
  }

  /**
   * Route browser events to the tab that produced them.
   *
   * Before Phase 1 every event went to one handler and `Page.frameNavigated`
   * bumped `activeTabId`'s page state — so a navigation in tab 3 silently
   * invalidated tab 1's refs and left tab 3's alive (D1). Every handler here is
   * therefore `sessionId`-keyed, never `activeTabId`-keyed.
   *
   * Crash and detach are NOT handled here: `cdp/targets.mjs` already owns those
   * transitions, and duplicating them would give two sources of truth for
   * liveness. The adapter subscribes to the target manager instead.
   */
  #registerEventHandlers() {
    this.transport.on("Page.frameNavigated", (params, sessionId) => {
      // A sub-frame navigation must not invalidate the tab's refs: only the main
      // frame's document defines the page state.
      if (params?.frame?.parentId !== undefined) return;
      const tab = this.#tabBySession(sessionId);
      if (tab) tab.pageState += 1;
    });

    for (const method of ["Browser.downloadWillBegin", "Page.downloadWillBegin"]) {
      this.transport.on(method, (params) => this.#onDownloadWillBegin(params));
    }
    this.transport.on("Browser.downloadProgress", (params) => this.#onDownloadProgress(params));

    // Liveness comes from the target manager, which is the single owner of the
    // attached/detached/crashed state.
    // In-flight request accounting, per session so tab 1's polling feed cannot
    // keep tab 2 from ever settling.
    this.transport.on("Network.requestWillBeSent", (/** @type {any} */ params, /** @type {string | undefined} */ sessionId) => {
      if (!sessionId) return;
      const set = this.inFlightBySession.get(sessionId) ?? new Set();
      set.add(String(params?.requestId));
      this.inFlightBySession.set(sessionId, set);
    });
    for (const done of ["Network.loadingFinished", "Network.loadingFailed"]) {
      this.transport.on(done, (/** @type {any} */ params, /** @type {string | undefined} */ sessionId) => {
        if (!sessionId) return;
        this.inFlightBySession.get(sessionId)?.delete(String(params?.requestId));
      });
    }

    this.targets.on("crashed", (payload) => {      const tab = this.#byTargetId(payload?.targetId);
      if (tab) {
        tab.alive = false;
        tab.pageState += 1;
      }
    });
    this.targets.on("detached", (payload) => {
      const tab = this.#byTargetId(payload?.targetId);
      if (tab) {
        tab.alive = false;
        tab.pageState += 1;
      }
    });
  }

  /**
   * @param {Record<string, any>} params
   */
  #onDownloadWillBegin(params) {
    const guid = String(params?.guid ?? `download-${Date.now()}`);
    this.downloads.set(guid, {
      id: guid,
      filename: String(params?.suggestedFilename ?? "download"),
      status: "downloading",
      url: params?.url == null ? null : String(params.url),
    });
  }

  /**
   * @param {Record<string, any>} params
   */
  #onDownloadProgress(params) {
    const current = this.downloads.get(String(params?.guid));
    if (!current) return;
    current.status = String(params?.state ?? current.status);
    if (current.status === "completed") {
      current.path = params?.filePath == null ? null : String(params.filePath);
    }
  }

  /**
   * @param {string | undefined} sessionId
   * @returns {TabRecord | undefined}
   */
  #tabBySession(sessionId) {
    if (!sessionId) return undefined;
    for (const tab of this.tabs.values()) {
      if (tab.sessionId === sessionId) return tab;
    }
    return undefined;
  }

  /**
   * @param {string | undefined} targetId
   * @returns {TabRecord | undefined}
   */
  #byTargetId(targetId) {
    if (!targetId) return undefined;
    for (const tab of this.tabs.values()) {
      if (tab.targetId === targetId) return tab;
    }
    return undefined;
  }

  /**
   * @param {string} expression
   * @param {string | null | undefined} tabId
   * @param {{timeoutMs?: number}} [options]
   * @returns {Promise<any>}
   */
  async #evaluate(expression, tabId, options = {}) {
    const tab = this.#tab(tabId);
    const result = await this.transport.send(
      "Runtime.evaluate",
      { expression, returnByValue: true, awaitPromise: true },
      tab.sessionId,
      options,
    );
    if (result.exceptionDetails) throw new Error("NAVIGATION_FAILED");
    return result.result?.value;
  }

  /**
   * Stamp the current document so a later wait can tell "new page" from
   * "the page that was already loaded".
   * @param {string | null | undefined} [tabId]
   */
  async stampDocument(tabId) {
    const token = `nav-${Date.now()}-${Math.random().toString(36).slice(2)}`;
    await this.#evaluate(
      `window.__octaviusNavToken = ${JSON.stringify(token)}; true`,
      tabId,
    ).catch(() => undefined);
    return token;
  }

  /**
   * Wait until the document identified by `token` has been REPLACED and the
   * new one has finished parsing.
   *
   * `document.readyState` alone is not a navigation signal: immediately after
   * `Page.reload` / `Page.navigate` the previous document is still current, so
   * readyState is still `"complete"` and a readyState poll returns on its first
   * iteration (~40ms in practice). Link extraction then read the stale DOM and
   * a real search engine page came back as "0 results". Comparing a token that
   * only exists in the old document is what makes the wait mean something.
   *
   * @param {string | null | undefined} tabId
   * @param {string} token
   * @param {number} [timeoutMs]
   */
  async waitForNavigation(tabId, token, timeoutMs = 15000) {
    const deadline = Date.now() + timeoutMs;
    let replaced = false;
    for (;;) {
      const stillOld = await this.#evaluate(
        `window.__octaviusNavToken === ${JSON.stringify(token)}`,
        tabId,
      ).catch(() => false);
      if (stillOld === false) replaced = true;
      if (replaced) {
        const state = await this.#evaluate("document.readyState", tabId).catch(
          () => "loading",
        );
        if (state === "complete") return;
      }
      if (Date.now() > deadline) {
        // A page that never reported completion must not hang the caller; the
        // DOM is readable even if some subresource is still in flight.
        if (replaced) return;
        throw new Error("ACTION_TIMEOUT");
      }
      await new Promise((r) => setTimeout(r, 100));
    }
  }



  /**
   * @param {string | null | undefined} tabId
   * @returns {TabRecord}
   * @throws {Error} TAB_NOT_FOUND | TAB_CRASHED
   */
  #tab(tabId) {
    const tab = this.tabs.get(tabId ?? this.activeTabId ?? "");
    if (!tab) throw new Error("TAB_NOT_FOUND");
    if (!tab.alive || !this.targets.isAlive(tab.targetId)) {
      const err = new Error("TAB_CRASHED");
      /** @type {CodedError} */ (err).code = "TAB_CRASHED";
      throw err;
    }
    return tab;
  }

  /**
   * Run one perceive and return the PageModel (Phase 2, C12-C16).
   *
   * The seam that replaces the flat `observe()` for anything the model reasons
   * about. `observe()` is kept because `browser_observe` and the Rust
   * `Observation` type still consume it until Phase 6.
   *
   * @param {{tabId?: string, level?: number, intent?: string, limits?: Record<string, any>, viewport?: {width: number, height: number}}} [options]
   * @returns {Promise<{model: any, raw: any, errors: string[]}>}
   */
  async perceive({ tabId, level = 2, intent, limits, viewport } = {}) {
    // Validate the request BEFORE touching the browser. Resolving the tab first
    // meant a caller with no open session got `TAB_NOT_FOUND` for a malformed
    // level, so the one error they could have fixed from the message was hidden
    // behind an unrelated one.
    const requestErrors = validatePerceptionRequest(level, intent);
    if (requestErrors.length) {
      return { model: null, raw: null, errors: requestErrors };
    }

    const tab = this.#tab(tabId);
    const resolvedTabId = tabId ?? this.activeTabId ?? "";
    const pageStateId = `page-${tab.pageState}`;

    // The cached model is deliberately KEPT across a page-state bump rather than
    // dropped. Dropping it produced `diff: null`, so the model was never told
    // the page had navigated — it just saw a page with no history. Keeping it
    // lets `diffPages` recognise the new document from the differing
    // `stateId` and report `navigation: true` with no element churn, which is
    // both honest and the thing the UI's "diff display" row depends on.
    const prev = this.lastModelByTab.get(resolvedTabId) ?? null;

    const result = await perceive({
      transport: this.transport,
      targets: this.targets,
      tabId: resolvedTabId,
      targetId: tab.targetId,
      sessionId: tab.sessionId,
      level,
      intent,
      limits,
      pageStateId,
      viewport,
      registry: this.refs,
      prev,
    });

    if (result.errors.length) return result;
    this.lastModelByTab.set(resolvedTabId, result.model);
    return result;
  }

  /**
   * Resolve a model-facing ref to the internal handle needed to act on it.
   *
   * Uses the fingerprint for re-acquisition, so a ref that survived a soft
   * re-render still addresses the right control. This is the "fingerprint-based
   * re-acquisition" half of §0.C/§5.1; Phase 3 (C18) is what calls it.
   *
   * @param {{tabId?: string, pageStateId?: string, ref?: string, role?: string, name?: string}} target
   * @returns {{tabId: string, pageStateId: string, backendNodeId: number} | null}
   */
  resolveRef(target) {
    const tab = this.tabs.get(target.tabId ?? this.activeTabId ?? "");
    if (!tab) return null;
    const pageStateId = target.pageStateId ?? `page-${tab.pageState}`;
    if (pageStateId !== `page-${tab.pageState}`) return null;
    const record = target.ref ? this.refs.byRef(/** @type {string} */ (target.tabId ?? this.activeTabId ?? ""), pageStateId, target.ref) : null;
    if (!record) return null;
    return { tabId: /** @type {string} */ (target.tabId ?? this.activeTabId ?? ""), pageStateId, backendNodeId: record.backendNodeId };
  }

  /**
   * The stale-reference guard.
   *
   * §0.C/§5.1 call this "state-scoped stable refs with fingerprint-based
   * re-acquisition". Phase 1 validates the two components that actually exist on
   * the wire today — `(tabId, pageStateId)` — and the seam for the other two is
   * documented below. Inventing validation for `backendNodeId`/`fingerprint`
   * before Phase 2 produces them would be dead code that always passes.
   *
   * @param {{tabId?: string, pageStateId?: string} | null} ref
   * @param {TabRecord} tab
   * @param {string | null | undefined} tabId
   */
  #checkRef(ref, tab, tabId) {
    if (!ref) return;
    // Phase 3 (C17) completes the tuple in `actions/resolve.mjs`:
    //   1. tabId must match the submitting tab
    //   2. pageStateId must match the tab's current epoch -> else STALE_PAGE
    //   3. backendNodeId must still be alive -> else re-perceive + fingerprint
    //      re-acquisition -> STALE_NODE_RECOVERED
    // Steps 1 and 2 are enforced here; step 3 needs the PageModel fields that
    // Phase 2 introduces.
    if (ref.tabId && tabId && ref.tabId !== tabId) {
      const err = new Error("STALE_ELEMENT");
      /** @type {CodedError} */ (err).code = "STALE_ELEMENT";
      throw err;
    }
    if (ref.pageStateId && ref.pageStateId !== `page-${tab.pageState}`) {
      const err = new Error("STALE_ELEMENT");
      /** @type {CodedError} */ (err).code = "STALE_ELEMENT";
      throw err;
    }
  }

  /** @param {string | null | undefined} [tabId] @returns {Promise<Observation>} */
  async observe(tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    await this.#evaluate(
      `if (!window.__octaviusUserInputBound) { window.__octaviusUserInput = false; document.addEventListener('pointerdown', (e) => { if (e.isTrusted) window.__octaviusUserInput = true; }, true); document.addEventListener('keydown', (e) => { if (e.isTrusted) window.__octaviusUserInput = true; }, true); window.__octaviusUserInputBound = true; } true`,
      id,
    );
    if (await this.#evaluate("window.__octaviusUserInput === true", id)) {
      this.owner = "user";
      tab.owner = "user";
    }
    const value = /** @type {ScrapedPage} */ (await this.#evaluate(SCRAPER_SOURCE, id));
    const obs = buildObservation({
      session: this.session ?? { sessionId: "", surfaceId: "" },
      tab: { id: id ?? "" },
      page: { id: `page-${tab.pageState}`, owner: this.owner },
      url: value.url, origin: value.origin, title: value.title,
      loading: value.readyState !== "complete",
      lifecycle: value.readyState === "complete" ? "ready" : "navigating",
      authState: detectAuthState(value),
      elements: value.elements, text: value.text, prev: tab.prev,
    });
    tab.prev = obs;
    return obs;
  }

  // GATE 8: bounded structural link extraction for browser-grounded search.
  //
  // Moved to `perception/links.mjs` in Phase 4 (C23). The `{text, href, context}`
  // shape is FROZEN - `search.rs:50-54` parses it and
  // `research-extraction-contract.test.ts:85-91` pins it - so `toFrozenShape`
  // returns exactly those three fields and nothing else. What changed is that the
  // collector is now per-tab and descends into same-origin frames: a great many
  // search, map and booking widgets render inside an iframe, and a sweep of the
  // top document alone reports such a page as having no results at all.
  /** @param {string | null | undefined} [tabId] @returns {Promise<PageLink[]>} */
  async links(tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    return toFrozenShape(await captureLinks(this.transport.send.bind(this.transport), tab.sessionId));
  }

  /**
   * Bounded, redacted page source for structured extraction.
   *
   * The redaction used to be one regex. It caught a single quoting style and
   * nothing else, and it never caught a value set through the DOM property at
   * all - because such a value is not present in `outerHTML`, so no regex over
   * `outerHTML` can find it. That was the real D12 leak: perception correctly
   * reported the field as a credential while this function handed its contents to
   * the model in the same response.
   *
   * Phase 4 (C23) replaces it with a DOM walk over a CLONE, which catches every
   * quoting style because it asks the DOM what attributes exist rather than
   * pattern-matching text. See `perception/source.mjs`.
   *
   * @param {string | null | undefined} [tabId]
   */
  async pageSource(tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    return captureSource(this.transport.send.bind(this.transport), tab.sessionId);
  }

  /** @param {string | null | undefined} tabId @param {string} url */
  async navigate(tabId, url) {
    const safe = assertTopLevelUrl(url);
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    const token = await this.stampDocument(id);
    await this.transport.send("Page.navigate", { url: safe }, tab.sessionId);
    await this.waitForNavigation(id, token);
    tab.pageState += 1;
    return this.observe(id);
  }

  /** @param {string | null | undefined} [tabId] */
  async back(tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    const token = await this.stampDocument(id);
    await this.transport.send("Page.goBack", {}, tab.sessionId);
    await this.waitForNavigation(id, token);
    // D2: these three never bumped pageState, so every ref minted before a
    // back/forward/reload stayed "valid" against a page that no longer existed.
    tab.pageState += 1;
    return this.observe(id);
  }

  /** @param {string | null | undefined} [tabId] */
  async forward(tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    const token = await this.stampDocument(id);
    await this.transport.send("Page.goForward", {}, tab.sessionId);
    await this.waitForNavigation(id, token);
    tab.pageState += 1;
    return this.observe(id);
  }

  /** @param {string | null | undefined} [tabId] */
  async reload(tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    const token = await this.stampDocument(id);
    await this.transport.send("Page.reload", {}, tab.sessionId);
    await this.waitForNavigation(id, token);
    tab.pageState += 1;
    return this.observe(id);
  }

  /**
   * Run one v1.2 action end to end: resolve, act, settle, verify.
   *
   * The four stages are the same for every action and none of them is optional.
   * Skipping `settle` means reading the page mid-render; skipping `verify` means
   * reporting success for a click that hit the backdrop.
   *
   * @param {any} request
   * @returns {Promise<{action: string, result: any, verified: any, settle: any, observation: Observation}>}
   */
  async act(request) {
    const id = request.tab_id ?? request.tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    const action = String(request.action ?? request.type ?? "").replace(/^input\./, "");
    // The stale boundary covers every action, including ones that take no ref.
    // A keyboard press issued against a page the caller has not seen types into
    // whatever happens to be focused — a silent action on an unseen page, which
    // is exactly what STALE_PAGE exists to prevent. Refusing here speaks the
    // same directive the ref path throws in `#resolve`, so one boundary holds
    // for all twelve ref-taking tools instead of eleven plus an exception.
    const statedPage = request.ref?.pageStateId;
    const currentPageStateId = `page-${tab.pageState}`;
    if (statedPage && statedPage !== currentPageStateId) {
      throw codedError(
        "STALE_PAGE",
        `The page changed since this ref was issued (${statedPage} -> ${currentPageStateId}). Perceive again and use a fresh ref.`,
      );
    }
    const ref = request.ref ?? { ref: request.element_id ?? request.elementId, role: request.role, name: request.name };
    const ctx = this.#actionContext(tab);
    const settleCtx = this.#settleContext(tab);

    // --- the pre-action snapshot, needed to verify anything afterwards ----
    const before = await this.#snapshot(tab);

    /** @type {any} */
    let result;
    // The node the action addressed, for the verify step. Only `type`
    // verifies against the node itself (`verifyTypedValue` reads it back);
    // every other action verifies against declared postconditions, so this
    // stays unset for them rather than carrying a stale id.
    /** @type {number | undefined} */
    let verifyBackendNodeId;
    switch (action) {
      case "act":
      case "click":
        result = await actions.click(ctx, (await this.#resolve(tab, ref)).backendNodeId);
        break;
      case "doubleClick":
        result = await actions.doubleClick(ctx, (await this.#resolve(tab, ref)).backendNodeId);
        break;
      case "hover":
        result = await actions.hover(ctx, (await this.#resolve(tab, ref)).backendNodeId);
        break;
      case "type": {
        const typed = await this.type(id, request.element_id ?? request.elementId, request.text ?? "", ref);
        result = typed.result;
        verifyBackendNodeId = typed.backendNodeId;
        break;
      }
      case "keyboard":
        result = await actions.pressKey(ctx, request.spec ?? request.key);
        break;
      case "check":
        result = await forms.setChecked(formsCtx(this, tab), (await this.#resolve(tab, ref)).backendNodeId, request.checked);
        break;
      case "radio":
        result = await forms.setRadio(formsCtx(this, tab), (await this.#resolve(tab, ref)).backendNodeId);
        break;
      case "select":
        result = await forms.selectOption(
          formsCtx(this, tab),
          (await this.#resolve(tab, ref)).backendNodeId,
          request.value,
          { axRole: ref?.role },
        );
        break;
      case "slider":
        result = await forms.setSlider(formsCtx(this, tab), (await this.#resolve(tab, ref)).backendNodeId, request.value);
        break;
      case "setDate":
        result = await forms.setDate(
          formsCtx(this, tab),
          (await this.#resolve(tab, ref)).backendNodeId,
          { year: request.year, month: request.month, day: request.day },
          { axRole: ref?.role },
        );
        break;
      case "upload":
        result = await forms.uploadFile(formsCtx(this, tab), (await this.#resolve(tab, ref)).backendNodeId, request.path, {
          preValidated: request.pre_validated === true || request.preValidated === true,
        });
        break;
      case "drag": {
        const source = await this.#resolve(tab, request.source_ref ?? request.sourceRef ?? ref);
        const target = await this.#resolve(tab, request.target_ref ?? request.targetRef ?? {});
        result = await drag.dragTo(
          {
            ...ctx,
            readBox: async (id_) => (await actions.locate(ctx, id_))?.box ?? null,
            isInViewport: async (x, y) => this.#inViewport(tab, x, y),
          },
          source.backendNodeId,
          target.backendNodeId,
          { steps: request.steps },
        );
        break;
      }
      default:
        throw codedError("UNKNOWN_ACTION", `No action named "${action}".`);
    }

    // --- settle, then verify --------------------------------------------
    const settleResult = await settle(settleCtx, { timeoutMs: request.settle_timeout_ms ?? request.settleTimeoutMs });
    const verified = await verifyPostcondition(
      this.#verifyContext(tab),
      action === "act" ? "click" : action,
      { ...request, backendNodeId: verifyBackendNodeId },
      before,
    );

    return {
      action,
      result,
      settle: settleResult,
      verified,
      observation: await this.observe(id),
    };
  }

  /**
   * @param {TabRecord} tab
   * @returns {any}
   */
  #settleContext(tab) {
    return {
      readReadyState: async () => {
        const state = await this.transport.send("Runtime.evaluate", { expression: "document.readyState", returnByValue: true }, tab.sessionId);
        return { readyState: String(state?.result?.value ?? "complete") };
      },
      inFlightRequests: async () => this.#inFlight(tab),
      sampleStructure: async () => {
        const { model } = await this.perceive({ tabId: this.#tabId(tab), level: 2 });
        return model.interactive;
      },
      sleep: (/** @type {number} */ ms) => new Promise((resolve) => setTimeout(resolve, ms)),
    };
  }

  /**
   * @param {TabRecord} tab
   * @returns {any}
   */
  #verifyContext(tab) {
    return {
      readPage: async () => {
        const state = await this.transport.send(
          "Runtime.evaluate",
          { expression: "({url: location.href, title: document.title})", returnByValue: true },
          tab.sessionId,
        );
        return { url: String(state?.result?.value?.url ?? ""), title: String(state?.result?.value?.title ?? "") };
      },
      readElements: async () => (await this.perceive({ tabId: this.#tabId(tab), level: 2 })).model.interactive,
      readFocus: async () => {
        const state = await this.transport.send(
          "Runtime.evaluate",
          {
            expression:
              "(() => { const a = document.activeElement; if (!a || a === document.body) return null; return { role: a.getAttribute('role') || a.tagName.toLowerCase(), name: a.getAttribute('aria-label') || a.innerText || a.name || '' }; })()",
            returnByValue: true,
          },
          tab.sessionId,
        );
        return state?.result?.value ?? null;
      },
      readValue: async (/** @type {number} */ backendNodeId) => {
        // One implementation, not two: the control-state reader owns the
        // live-property read (and the password exclusion), so verify can
        // never drift from what the actions observed.
        const state = await this.readControlState(backendNodeId, tab);
        if (!state) return null;
        return { value: state.value, credential: state.credential };
      },
      readDownloads: async () => [...this.downloads.values()].map((d) => ({ guid: d.id, state: d.status })),
    };
  }

  /**
   * The structural snapshot a postcondition is compared against.
   * @param {TabRecord} tab
   */
  async #snapshot(tab) {
    try {
      const { model } = await this.perceive({ tabId: this.#tabId(tab), level: 2 });
      return {
        url: model.page.url,
        refs: model.interactive.map((/** @type {any} */ e) => e.ref),
        listCount: model.interactive.filter((/** @type {any} */ e) => e.role === "list" || e.role === "listitem").length,
      };
    } catch {
      return { url: "", refs: [], listCount: 0 };
    }
  }

  /**
   * How many requests this tab has in flight, from the Network domain events.
   * @param {TabRecord} tab
   */
  #inFlight(tab) {
    const state = this.inFlightBySession.get(tab.sessionId);
    return state ? state.size : 0;
  }

  /**
   * @param {TabRecord} tab
   * @param {number} x
   * @param {number} y
   */
  async #inViewport(tab, x, y) {
    const state = await this.transport.send(
      "Runtime.evaluate",
      { expression: `(${x} >= 0 && ${y} >= 0 && ${x} <= innerWidth && ${y} <= innerHeight)`, returnByValue: true },
      tab.sessionId,
    );
    return state?.result?.value === true;
  }

  /**
   * The context `actions/*` needs, for one tab.
   *
   * Built here rather than passed around so that no action can accidentally be
   * dispatched down the wrong session — the D1 defect, in a new shape.
   *
   * @param {TabRecord} tab
   * @returns {import("./actions/act.mjs").ActionContext}
   */
  /**
   * Resolve a ref to the point a real pointer would have to travel to.
   *
   * This exists so Rust can move the OS cursor *before* the click is dispatched,
   * because the ghost cursor in `cursor.rs` is a screen-space API and the only
   * thing that knows a ref's document-space box is here. Splitting it out also
   * means the locate step is not run twice per click: `pointerAction` still
   * locates on its own, which is correct — the element can move between the probe
   * and the dispatch, and the second locate is what catches that.
   *
   * Read-only. No input is dispatched and no DOM state is touched.
   *
   * @param {string | null | undefined} tabId
   * @param {{tabId?: string, pageStateId?: string, ref?: string, role?: string, name?: string} | string | null} ref
   * @returns {Promise<{cssX: number, cssY: number, box: any, cursor: string}>}
   */
  async resolvePoint(tabId, ref) {
    const tab = this.#tab(tabId);
    // `#resolve` speaks the ref-tuple shape; a bare string is accepted here so the
    // dispatcher can pass `request.ref` straight through.
    const target =
      typeof ref === "string" ? (ref ? { ref } : null) : ref;
    const resolved = await this.#resolve(tab, target);
    const found = await actions.locate(
      this.#actionContext(tab),
      resolved.backendNodeId,
    );
    if (!found) {
      throw codedError(
        "ELEMENT_NOT_OBSCURED",
        `Node ${resolved.backendNodeId} has no usable box, so there is nowhere to point. It is hidden, collapsed, or off-screen.`,
      );
    }
    return {
      cssX: found.centre.x,
      cssY: found.centre.y,
      box: found.box,
      // Never `"os"` here. The OS move happens on the Rust side, after this
      // returns; claiming it before it happened is exactly the dishonest
      // `cursor` report §8.5 exists to prevent.
      cursor: "cdp-fallback",
    };
  }

  #actionContext(/** @type {any} */ tab) {
    return {
      send: this.transport.send.bind(this.transport),
      sessionId: tab.sessionId,
      // No `sendInputCursor`. The OS cursor path lives in Rust, which is the only
      // process that holds the window handle; wiring a callback into this context
      // would deadlock, because `Worker::request` is a blocking read on the same
      // stdin/stdout pair the callback would have to answer over.
      cursor: /** @type {any} */ ("cdp-fallback"),
    };
  }

  /**
   * Resolve a ref to a live node, or throw the precise reason (§5.2, C17).
   *
   * @param {TabRecord} tab
   * @param {{tabId?: string, pageStateId?: string, ref?: string, role?: string, name?: string} | null} target
   * @returns {Promise<{backendNodeId: number, ref: string, status: "live" | "recovered"}>}
   */
  async #resolve(tab, target) {
    const pageStateId = `page-${tab.pageState}`;
    if (!target?.ref) {
      throw codedError("ELEMENT_NOT_FOUND", "No ref was supplied, so there is nothing to act on.");
    }
    const record = this.refs.byRef(this.#tabId(tab), pageStateId, target.ref);
    const result = await resolveRef({
      ref: target.ref,
      pageStateId: target.pageStateId,
      currentPageStateId: pageStateId,
      tabId: target.tabId,
      currentTabId: this.#tabId(tab),
      hint: { role: target.role ?? record?.role, name: target.name ?? record?.name },
      record,
      allowRecovery: true,
      ctx: {
        isAlive: async (backendNodeId) => {
          try {
            const node = await this.transport.send("DOM.describeNode", { backendNodeId }, tab.sessionId);
            return !!node?.node;
          } catch {
            return false;
          }
        },
        rePerceive: async (/** @type {string} */ fingerprint) => {
          const { model } = await this.perceive({ tabId: this.#tabId(tab), level: 2 });
          if (fingerprint === "__all__") return { interactive: model.interactive };
          return model.interactive.find((/** @type {any} */ e) => fingerprintOf(e) === fingerprint) ?? null;
        },
      },
    });
    if (!result.ok) throw codedError(result.code, result.message);
    return { backendNodeId: result.backendNodeId, ref: result.ref, status: result.status };
  }

  /**
   * @param {TabRecord} tab
   * @returns {string}
   */
  #tabId(tab) {
    for (const [id, record] of this.tabs) if (record === tab) return id;
    return "";
  }

  /**
   * Click by ref, with real CDP input.
   *
   * The superseded implementation was a synthetic DOM call:
   * `document.querySelector('[data-octavius-ref="e3"]').click()`. That is not a
   * user interaction: it cannot be seen, moves no cursor, bypasses every
   * overlay/pointer-events/z-order check a real click is subject to, and
   * succeeds on elements no human could click. C18 deletes it.
   *
   * @param {string | null | undefined} tabId
   * @param {unknown} elementId the ref (kept for wire compatibility)
   * @param {{tabId?: string, pageStateId?: string, ref?: string, role?: string, name?: string} | null} ref
   * @returns {Promise<{result: any, observation: Observation}>}
   */
  async click(tabId, elementId, ref) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    const resolved = await this.#resolve(tab, { ...ref, ref: ref?.ref ?? String(elementId ?? "") });
    const result = await actions.click(this.#actionContext(tab), resolved.backendNodeId);
    return { result, observation: await this.observe(id) };
  }

  /**
   * Type by ref, with real focus and real text insertion.
   *
   * The credential gate is the full C14 classifier, not `type === 'password'`:
   * a one-time-code field is a credential too.
   *
   * @param {string | null | undefined} tabId
   * @param {unknown} elementId
   * @param {string} text
   * @param {{tabId?: string, pageStateId?: string, ref?: string, role?: string, name?: string} | null} ref
   * @returns {Promise<{result: any, observation: Observation, backendNodeId: number}>}
   */
  async type(tabId, elementId, text, ref) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    const resolved = await this.#resolve(tab, { ...ref, ref: ref?.ref ?? String(elementId ?? "") });
    // The element is re-derived from the registry so the credential gate sees the
    // DOM attributes, not just the role.
    const record = this.refs.byRef(this.#tabId(tab), `page-${tab.pageState}`, resolved.ref);
    // The credential verdict travels with the ref because the perception layer
    // computed it with the AX node AND the DOM attributes in hand. Re-deriving it
    // here from a partial reconstruction would be less accurate, and the whole
    // point of C14's wider classifier is that it is never reduced to
    // `type === "password"`.
    const result = await actions.typeInto(this.#actionContext(tab), resolved.backendNodeId, text, {
      element: { credential: record?.credential, role: record?.role },
    });
    return { result, observation: await this.observe(id), backendNodeId: resolved.backendNodeId };
  }

  /**
   * @param {string} key
   * @param {string | null | undefined} [tabId]
   */
  async press(key, tabId) {
    const tab = this.#tab(tabId);
    // The fence lives in `actions/act.mjs` now, mirrored from
    // `chord_policy.rs` and asserted equal by C21. The old inline 11-element
    // `Set` was narrower than the Rust allow-list, so `Space` and `F1`-`F12`
    // were refused by the worker while Rust permitted them.
    const result = await actions.pressKey(this.#actionContext(tab), key);
    return { result, observation: await this.observe(tabId) };
  }

  /**
   * @param {unknown} deltaX
   * @param {unknown} deltaY
   * @param {string | null | undefined} [tabId]
   */
  async scroll(deltaX, deltaY, tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    // `Input.dispatchMouseEvent{mouseWheel}` rather than `window.scrollBy`, so
    // the page sees a real wheel event: `scrollend` fires, lazy-load triggers,
    // and a scroll-linked header behaves the way it does for a human.
    const result = await actions.scrollBy(this.#actionContext(tab), Number(deltaX) || 0, Number(deltaY) || 0);
    return { result, observation: await this.observe(id) };
  }

  /** @param {string} [url] */
  async createTab(url) {
    const safe = url ? assertTopLevelUrl(url) : "about:blank";
    // `createTarget` attaches the new target as part of the call, so the tab has
    // a real session from the start. Before Phase 1 it was created and never
    // attached, so every later call still read tab 1.
    const targetId = await this.targets.createTarget(safe);
    const tabId = `t${this.tabs.size + 1}`;
    const sessionId = this.targets.sessionFor(targetId);
    const tab = {
      targetId,
      sessionId,
      pageState: 0,
      owner: this.owner,
      prev: /** @type {Observation | null} */ (null),
      alive: true,
    };
    this.tabs.set(tabId, tab);
    await this.#enableDomains(tab);
    this.activeTabId = tabId;
    // `Target.createTarget(url)` navigates as part of the call, so the tab is
    // sitting on about:blank with readyState "complete" when we get here. A
    // readyState wait therefore returns instantly and the next `observe()` /
    // `page.links` reads about:blank — the exact reason a search engine came
    // back as "0 results". Stamp the placeholder document and wait for it to be
    // replaced. Best-effort: a tab that never commits must still be usable.
    //
    // But when the commit lands BEFORE the stamp runs (a fast local page), the
    // stamp marks the NEW document and the wait below burns its whole timeout
    // waiting for a navigation that already happened — 15 dead seconds per tab.
    // Ask the document first: if it already shows the target URL complete,
    // there is nothing to wait for. Anything else (old document, mid-load,
    // redirect landing elsewhere) takes the stamp path exactly as before.
    const here = await this.#evaluate(
      `({ href: String(location.href), ready: String(document.readyState) })`,
      tabId,
    ).catch(() => null);
    if (here?.href !== safe || here?.ready !== "complete") {
      const token = await this.stampDocument(tabId);
      await this.waitForNavigation(tabId, token).catch(() => undefined);
    }
    return this.observe(tabId);
  }

  listTabs() { return [...this.tabs.keys()]; }

  /**
   * Switch to a tab, refusing one that is not attached or has died.
   * @param {string} tabId
   */
  async switchTab(tabId) {
    if (!this.tabs.has(tabId)) throw new Error("TAB_NOT_FOUND");
    // Validating liveness is the point: `switchTab` used to flip a variable and
    // then observe, so switching to a dead tab returned the *old* page's model
    // — a page model that lied about which tab it was on (D1).
    this.#tab(tabId);
    this.activeTabId = tabId;
    return this.observe(tabId);
  }

  /** @param {string | null | undefined} tabId */
  async closeTab(tabId) {
    const id = tabId ?? this.activeTabId ?? "";
    const tab = this.#tab(id);
    await this.targets.closeTarget(tab.targetId);
    this.tabs.delete(id);
    if (!this.tabs.size) {
      this.activeTabId = null;
      return null;
    }
    // Pick the next ATTACHED, alive tab. Falling back to insertion order could
    // select a tab whose target has gone.
    const next = [...this.tabs.values()].find((candidate) => this.targets.isAlive(candidate.targetId));
    this.activeTabId = next ? [...this.tabs.entries()].find(([, v]) => v === next)?.[0] ?? null : null;
    if (!this.activeTabId) return null;
    return this.observe(this.activeTabId);
  }

  /**
   * @param {string} url
   * @param {string} [filename]
   * @param {string} [toolRequestId]
   */
  async requestDownload(url, filename, toolRequestId) {
    const safe = assertTopLevelUrl(url);
    const previous = new Set(this.downloads.keys());
    const tab = this.#tab(undefined);
    void this.transport.send("Page.navigate", { url: safe }, tab.sessionId).catch(() => undefined);
    const deadline = Date.now() + 8000;
    while (Date.now() < deadline && ![...this.downloads.keys()].some((id) => !previous.has(id))) {
      await new Promise((r) => setTimeout(r, 100));
    }
    const current = [...this.downloads.entries()].find(([id]) => !previous.has(id))?.[1]
      ?? { id: `download-${Date.now()}`, filename: filename ?? "download", status: "requested", url: safe };
    current.requestedFilename = filename ?? current.filename;
    this.downloads.set(current.id, current);
    if (toolRequestId) this.requestToDownload.set(toolRequestId, current.id);
    return current;
  }

  /** @param {string} id @returns {DownloadRecord | null} */
  downloadStatus(id) { return this.downloads.get(id) ?? null; }

  takeControl() {
    this.owner = "user";
    for (const tab of this.tabs.values()) tab.owner = "user";
  }

  pause() { this.takeControl(); }

  /**
   * Returning control forces a fresh page state on every tab: the human may
   * have navigated, typed or logged in while holding it, so any ref the agent
   * still holds is meaningless.
   */
  resume() {
    this.owner = "agent";
    for (const tab of this.tabs.values()) {
      tab.owner = "agent";
      tab.pageState += 1;
      tab.prev = null;
    }
  }

  async resetInputFlag() {
    for (const tabId of this.tabs.keys()) {
      await this.#evaluate("window.__octaviusUserInput = false; true", tabId).catch(() => undefined);
    }
  }

  close() { this.transport.close(); }

  get connected() { return this.transport.connected(); }

  /** Diagnostics ring buffer (§153). Redacted by the transport. */
  diagnostics() { return this.transport.diagnostics(); }
}
