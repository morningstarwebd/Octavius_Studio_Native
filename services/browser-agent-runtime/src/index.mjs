import { createInterface } from "node:readline";
import { CdpBrowserAdapter } from "./adapter.mjs";

// MUST equal PROTOCOL_VERSION in apps/desktop/src-tauri/src/browser/protocol.rs.
// `protocol.rs` is the single source of truth; `test/protocol.test.mjs` parses
// both files and fails if they disagree, and `agent-x-runtime-drift.test.ts`
// does the same from the TypeScript side.
const protocolVersion = "1.2";
const adapter = new CdpBrowserAdapter();

/**
 * The full action surface advertised in `hello.ok`.
 *
 * Before Phase 1 this list omitted even `source` and `links`, both of which the
 * worker has always dispatched — so a capability-gating caller had no way to
 * learn they existed.
 */
const CAPABILITIES = [
  // navigation + observation
  "navigate", "observe", "links", "source", "perceive",
  // actuation — every entry in the plan's §5.5 surface
  "click", "doubleClick", "hover", "type", "press", "keyboard", "scroll",
  "select", "check", "radio", "slider", "setDate", "upload", "drag",
  // tabs, downloads, ownership
  "tabs", "download", "takeover", "pause", "resume", "status",
];

/**
 * The eleven v1.2 actuation commands, dispatched as a group.
 *
 * They land in Phase 3 (C17-C21) alongside the real-input action surface, so
 * each one answers `NOT_IMPLEMENTED` until then. The list is a named constant
 * rather than a literal `if (t === "…")` chain so `test/protocol.test.mjs` can
 * read the worker's full dispatch surface from source.
 */
const V1_2_ACTIONS = [
  "input.act", "input.doubleClick", "input.hover", "input.select", "input.check",
  "input.radio", "input.slider", "input.setDate", "input.upload", "input.drag",
  "input.keyboard",
];

/**
 * Monotonic frame counter so Rust can detect a desynchronised stream (§1.5).
 * Every frame the worker emits carries it.
 */
let seq = 0;


/**
 * One frame from Rust on stdin. Everything is optional because the request is
 * untrusted input from another process: `handle()` validates per arm and
 * answers `BROWSER_PROTOCOL_MISMATCH` rather than hanging (D7).
 * @typedef {object} WorkerRequestFrame
 * @property {string} [type]
 * @property {string} [requestId]
 * @property {string} [sessionId]
 * @property {string} [tabId]
 * @property {string} [tab_id]
 * @property {string} [url]
 * @property {string} [elementId]
 * @property {string} [element_id]
 * @property {string} [text]
 * @property {string} [key]
 * @property {number} [deltaX]
 * @property {number} [deltaY]
 * @property {number} [delta_x]
 * @property {number} [delta_y]
 * @property {{pageStateId?: string} | null} [ref]
 * @property {number} [level] the perception level, 0-3
 * @property {string} [intent]
 * @property {Record<string, any>} [limits]
 * @property {string} [filename]
 * @property {string} [downloadId]
 * @property {string} [download_id]
 */

/** An `Error` that may carry a machine-readable `code`. */
/** @typedef {Error & {code?: string}} CodedError */

/**
 * Narrow an unknown catch binding to a message string. Every arm routes its
 * error text through this so the protocol frame is consistent.
 * @param {unknown} error
 * @returns {string}
 */
function messageOf(error) {
  return error instanceof Error ? error.message : String(error);
}

/**
 * @param {string} type
 * @param {string} requestId
 * @param {Record<string, unknown>} [payload]
 */
function respond(type, requestId, payload = {}) {
  process.stdout.write(`${JSON.stringify({ type, requestId, seq: seq++, ...payload })}\n`);
}

/**
 * @param {string} requestId
 * @param {string} code
 * @param {string} message
 */
function fail(requestId, code, message) {
  respond("operation.error", requestId, { code, message });
}

/**
 * @param {WorkerRequestFrame} request
 * @returns {string | undefined}
 */
function tabOf(request) {
  return request.tab_id ?? request.tabId ?? undefined;
}

async function safeObservation() {
  if (!adapter.connected) {
    return {
      session_id: "", surface_id: "", page_state_id: "page-0",
      active_tab_id: "none", owner: "agent", url: "", origin: "",
      title: "", loading: false, lifecycle: "closed", auth_state: "none",
      elements: [], relevant_text: "", changed_since_previous_state: false,
      trust: "untrusted-web-content", delta: { added: [], removed: [], textChanged: false },
    };
  }
  // `tabOf(null)` used to be called here inside a `try`. `tabOf` reads
  // `request.tab_id`, so passing `null` ALWAYS threw a TypeError and control
  // always fell through to the `catch`. The net behaviour was therefore
  // identical to `adapter.observe()` with no argument, which resolves to
  // `activeTabId`. Dead code removed in Phase 0; behaviour unchanged.
  try { return await adapter.observe(); }
  catch { return await adapter.observe(); }
}

/** @param {WorkerRequestFrame} request */
async function handle(request) {
  const t = request.type;
  if (t === "hello") {
    return respond("hello.ok", /** @type {string} */ (request.requestId), {
      protocolVersion,
      capabilities: CAPABILITIES,
    });
  }
  if (t === "session.open") {
    try {
      const observation = await adapter.openSession(/** @type {any} */ (request));
      respond("operation.ok", /** @type {string} */ (request.requestId), { observation });
    } catch (error) { fail(/** @type {string} */ (request.requestId), "BROWSER_NOT_READY", messageOf(error)); }
    return;
  }
  if (t === "session.close") {
    const observation = await safeObservation().catch(() => null);
    adapter.close();
    respond("operation.ok", /** @type {string} */ (request.requestId), { observation });
    return;
  }
  if (t === "session.status") {
    respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await safeObservation() });
    return;
  }
  try {
    if (t === "page.navigate") {
      try { respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.navigate(tabOf(request), /** @type {string} */ (request.url)) }); }
      catch (error) { fail(/** @type {string} */ (request.requestId), messageOf(error) === "NAVIGATION_BLOCKED" ? "NAVIGATION_BLOCKED" : "NAVIGATION_FAILED", messageOf(error)); }
      return;
    }
    if (t === "page.back") return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.back(tabOf(request)) });
    if (t === "page.forward") return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.forward(tabOf(request)) });
    if (t === "page.reload") return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.reload(tabOf(request)) });
    if (t === "page.observe") return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.observe(tabOf(request)) });
    // GATE 9: read-only structural page source (outerHTML + rendered text)
    // for structured extraction. No navigation, no input, no credentials.
    if (t === "page.source") {
      try { return respond("operation.ok", /** @type {string} */ (request.requestId), { source: await adapter.pageSource(tabOf(request)) }); }
      catch (error) { return fail(/** @type {string} */ (request.requestId), "EXTRACTION_UNAVAILABLE", messageOf(error)); }
    }
    // GATE 8: structural link extraction (resolved hrefs + block context)
    // for browser-grounded search cards. Read-only; no navigation.
    if (t === "page.links") {
      try { return respond("operation.ok", /** @type {string} */ (request.requestId), { links: await adapter.links(tabOf(request)) }); }
      catch (error) { return fail(/** @type {string} */ (request.requestId), "EXTRACTION_UNAVAILABLE", messageOf(error)); }
    }
    // The screen-space probe for the OS ghost cursor. Resolves a ref to the
    // document-space point a pointer would travel to and returns it WITHOUT
    // dispatching anything, so Rust can move the real cursor before the click
    // lands. Read-only; it is the one input-adjacent command that actuates nothing.
    if (t === "input.point") {
      try {
        const point = await adapter.resolvePoint(
          tabOf(request),
          request.ref ??
          (request.element_id || request.elementId
            ? { ref: /** @type {string} */ (request.element_id ?? request.elementId) }
            : null),
        );
        return respond("operation.ok", /** @type {string} */ (request.requestId), { point });
      } catch (error) {
        const code = /** @type {CodedError} */ (error).code ?? messageOf(error);
        if (code === "STALE_ELEMENT") return fail(/** @type {string} */ (request.requestId), "STALE_ELEMENT", "Element reference is stale — observe again");
        return fail(/** @type {string} */ (request.requestId), code || "ELEMENT_NOT_FOUND", messageOf(error));
      }
    }
    if (t === "input.click") {
      try {
        const observation = await adapter.click(tabOf(request), request.element_id ?? request.elementId, request.ref ?? null);
        return respond("operation.ok", /** @type {string} */ (request.requestId), { observation });
      } catch (error) {
        const code = /** @type {CodedError} */ (error).code ?? messageOf(error);
        if (code === "STALE_ELEMENT") return fail(/** @type {string} */ (request.requestId), "STALE_ELEMENT", "Element reference is stale — observe again");
        return fail(/** @type {string} */ (request.requestId), "ELEMENT_NOT_FOUND", "Element not found");
      }
    }
    if (t === "input.type") {
      try {
        const observation = await adapter.type(tabOf(request), request.element_id ?? request.elementId, /** @type {string} */ (request.text), request.ref ?? null);
        return respond("operation.ok", /** @type {string} */ (request.requestId), { observation });
      } catch (error) {
        const code = /** @type {CodedError} */ (error).code ?? messageOf(error);
        if (code === "ACTION_NOT_ALLOWED") return fail(/** @type {string} */ (request.requestId), "ACTION_NOT_ALLOWED", messageOf(error));
        if (code === "STALE_ELEMENT") return fail(/** @type {string} */ (request.requestId), "STALE_ELEMENT", "Element reference is stale — observe again");
        return fail(/** @type {string} */ (request.requestId), "ELEMENT_NOT_FOUND", "Element not found");
      }
    }
    if (t === "input.press") {
      try { return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.press(/** @type {string} */ (request.key), tabOf(request)) }); }
      catch (error) { return fail(/** @type {string} */ (request.requestId), "ACTION_NOT_ALLOWED", messageOf(error)); }
    }
    if (t === "input.scroll") {
      return respond("operation.ok", /** @type {string} */ (request.requestId), {
        observation: await adapter.scroll(request.delta_x ?? request.deltaX, request.delta_y ?? request.deltaY, tabOf(request)),
      });
    }

    // -----------------------------------------------------------------
    // v1.2 — the PageModel era.
    //
    // The perception and form-control actions land in Phases 2 and 3, which add
    // `perception/` and `actions/`. Until then each arm answers with an honest
    // `NOT_IMPLEMENTED` rather than silently succeeding, so a caller can never
    // mistake an unimplemented action for a completed one. The Rust side already
    // declares these variants (C5), so the protocol envelope exists in full.
    // -----------------------------------------------------------------
    if (t === "page.perceive") {
      try {
        const result = await adapter.perceive({
          tabId: tabOf(request),
          level: request.level ?? 2,
          intent: request.intent,
          limits: request.limits,
        });
        if (result.errors.length) {
          // An invalid level/intent is the caller's mistake, not a browser
          // failure, so it is named precisely rather than as a generic error.
          return fail(/** @type {string} */ (request.requestId), "INVALID_REQUEST", result.errors.join("; "));
        }
        return respond("operation.ok", /** @type {string} */ (request.requestId), {
          model: result.model,
        });
      } catch (error) {
        const code = messageOf(error);
        if (code === "TAB_NOT_FOUND" || code === "TAB_CRASHED") {
          return fail(/** @type {string} */ (request.requestId), code, code);
        }
        return fail(/** @type {string} */ (request.requestId), "PERCEPTION_FAILED", messageOf(error));
      }
    }
    for (const tag of V1_2_ACTIONS) {
      if (t === tag) {
        // Phase 3 (C17-C21) landed: every one of these is the real input path.
        // They are answered by `adapter.act`, which resolves the ref, dispatches
        // real CDP input, settles, and then verifies with evidence.
        try {
          return respond("operation.ok", /** @type {string} */ (request.requestId), await adapter.act(request));
        } catch (error) {
          // The three-tier resolver and the form controls both refuse with a
          // specific code, and the model needs that code — not a generic failure.
          // A missing tab is the one case worth re-labelling.
          const code = /** @type {any} */ (error)?.code ?? messageOf(error);
          const known = [
            "STALE_PAGE", "STALE_ELEMENT", "ELEMENT_NOT_FOUND", "TAB_MISMATCH",
            "ELEMENT_NOT_OBSCURED", "ELEMENT_DISABLED", "VERIFY_FAILED",
            "CREDENTIAL_FIELD_BLOCKED", "INVALID_VALUE", "INVALID_DATE",
            "VALUE_OUT_OF_RANGE", "OPTION_NOT_FOUND", "INVALID_PATH",
            "UPLOAD_NOT_PREVALIDATED", "DRAG_TARGET_LOST", "EMPTY_TEXT",
            "INVALID_SCROLL", "KEY_NOT_ALLOWLISTED", "CHORD_DENIED_BROWSER_CHROME",
            "UNKNOWN_ACTION",
          ];
          if (code === "TAB_NOT_FOUND" || code === "TAB_CRASHED") {
            return fail(/** @type {string} */ (request.requestId), code, code);
          }
          if (known.includes(String(code))) {
            return fail(/** @type {string} */ (request.requestId), String(code), messageOf(error));
          }
          return fail(/** @type {string} */ (request.requestId), "ACTION_FAILED", messageOf(error));
        }
      }
    }
    if (t === "tab.create") return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.createTab(request.url), tabs: adapter.listTabs() });
    if (t === "tab.list") return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await safeObservation(), tabs: adapter.listTabs() });
    if (t === "tab.switch") {
      try { return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await adapter.switchTab(/** @type {string} */ (request.tab_id ?? request.tabId)), tabs: adapter.listTabs() }); }
      catch { return fail(/** @type {string} */ (request.requestId), "TAB_NOT_FOUND", "Tab not found"); }
    }
    if (t === "tab.close") {
      const observation = await adapter.closeTab(request.tab_id ?? request.tabId).catch(() => null);
      return respond("operation.ok", /** @type {string} */ (request.requestId), { observation, tabs: adapter.listTabs() });
    }
    if (t === "session.take_control") { adapter.takeControl(); return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await safeObservation() }); }
    if (t === "session.resume") { adapter.resume(); await adapter.resetInputFlag(); return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await safeObservation() }); }
    if (t === "session.pause") { adapter.pause(); return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await safeObservation() }); }
    if (t === "download.request") {
      try {
        const download = await adapter.requestDownload(/** @type {string} */ (request.url), request.filename, request.requestId);
        return respond("operation.ok", /** @type {string} */ (request.requestId), { observation: await safeObservation(), download });
      } catch (error) { return fail(/** @type {string} */ (request.requestId), messageOf(error) === "NAVIGATION_BLOCKED" ? "NAVIGATION_BLOCKED" : "DOWNLOAD_FAILED", messageOf(error)); }
    }
    if (t === "download.status") {
      return respond("operation.ok", /** @type {string} */ (request.requestId), {
        observation: await safeObservation(),
        download: adapter.downloadStatus(/** @type {string} */ (request.download_id ?? request.downloadId)) ?? null,
      });
    }
  } catch (error) {
    return fail(/** @type {string} */ (request.requestId), "BROWSER_PROTOCOL_ERROR", messageOf(error));
  }
  fail(/** @type {string} */ (request.requestId), "ACTION_NOT_ALLOWED", "Unsupported browser operation");
}

const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
for await (const line of input) {
  if (!line.trim()) continue;
  /** @type {WorkerRequestFrame} */
  let request;
  try {
    request = JSON.parse(line);
  } catch {
    // D7: an unparseable line MUST produce a frame. Silently `continue`-ing
    // leaves Rust's blocking `read_line` (runtime.rs:116) waiting forever, so a
    // single malformed frame wedges the whole Tauri command thread.
    fail("unknown", "BROWSER_PROTOCOL_MISMATCH", "Unparseable worker request frame");
    continue;
  }
  try { await handle(request); }
  catch (error) { fail(/** @type {string} */ (request.requestId), "BROWSER_PROTOCOL_ERROR", messageOf(error)); }
}
adapter.close();
process.exit(0);
