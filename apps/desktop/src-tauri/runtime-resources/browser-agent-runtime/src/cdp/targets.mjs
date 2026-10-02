// Tab lifecycle over a browser-level CDP socket.
//
// This module exists because `Target.attachToTarget` used to be absent
// repo-wide, so `createTab` created a target that was **never attached`: the tab
// existed, the tab strip showed it, and every `Runtime.evaluate` still went to
// tab 1. `switchTab` then flipped a variable and read the *old* page, returning a
// page model that lied about which tab it was on (D1). The attach call is now in
// `attachOne` below - the C43 contract test asserts it is *invoked* rather than
// merely named, because this file used to describe the bug in its own header for
// several phases after the bug was fixed.
//
// This module makes every tab a first-class session: auto-attach, memoised
// `targetId -> sessionId`, and explicit lifecycle events. `attachOne` below is
// the call site.
//
// Edge cases the plan calls out, and how they are handled here:
//
//   * **A target created before autoAttach lands.** Reconciled against
//     `Target.getTargets` when `attachAll()` runs, so a target that was already
//     open is picked up rather than missed forever.
//   * **Renderer crash.** `Inspector.targetCrashed` marks the tab dead and the
//     adapter surfaces `TAB_CRASHED` instead of reading a dead page.
//   * **Detach.** `Target.detachedFromTarget` marks the tab dead rather than
//     silently routing commands to whatever session the id now resolves to.
//   * **Non-page targets.** Only `type === "page"` becomes a tab. Workers,
//     iframes, service workers and browser internals are filtered out — they
//     are not tabs and must never appear in the tab strip.

/** @typedef {import("./transport.mjs").CdpEventHandler} CdpEventHandler */

/**
 * @typedef {object} TabState
 * @property {string} targetId
 * @property {string} [sessionId] absent until attached
 * @property {boolean} attached
 * @property {boolean} alive false after a crash or a detach
 * @property {string} url
 * @property {string} title
 * @property {string} type
 * @property {() => void} [release] undo any patch the caller applied in onPatch
 */

/** Only page targets are tabs. Everything else is a browser internal. */
const TAB_TARGET_TYPE = "page";

/**
 * @param {ReturnType<typeof import("./transport.mjs").createTransport>} transport
 * @returns {{
 *   start: () => Promise<Array<{targetId: string, sessionId: string}>>,
 *   attach: (targetId: string) => Promise<string>,
 *   attachAll: () => Promise<Array<{targetId: string, sessionId: string}>>,
 *   detach: (targetId: string) => Promise<void>,
 *   closeTarget: (targetId: string) => Promise<void>,
 *   activateTarget: (targetId: string) => Promise<void>,
 *   createTarget: (url: string) => Promise<string>,
 *   sessionFor: (targetId: string) => string,
 *   targetFor: (sessionId: string) => string,
 *   listTabs: () => TabState[],
 *   tab: (targetId: string) => TabState | undefined,
 *   isAlive: (targetId: string) => boolean,
 *   on: (event: string, handler: (payload?: any) => void) => void,
 * }}
 */
export function createTargetManager(transport) {
  /** @type {Map<string, TabState>} */
  const tabs = new Map();
  /** @type {Map<string, string>} sessionId -> targetId */
  const bySession = new Map();
  /** @type {Map<string, Array<(payload?: any) => void>>} */
  const listeners = new Map();

  /**
   * @param {string} event
   * @param {any} [payload]
   */
  function emit(event, payload) {
    for (const handler of [...(listeners.get(event) ?? [])]) handler(payload);
  }

  /**
   * @param {string} event
   * @param {(payload?: any) => void} handler
   */
  function on(event, handler) {
    const list = listeners.get(event) ?? [];
    list.push(handler);
    listeners.set(event, list);
  }

  /**
   * Enable discovery + auto-attach on the browser socket, then adopt every page
   * target that already exists.
   *
   * @returns {Promise<Array<{targetId: string, sessionId: string}>>} what was adopted
   */
  async function start() {
    await transport.send("Target.setDiscoverTargets", { discover: true });
    await transport.send("Target.setAutoAttach", {
      autoAttach: true,
      waitForDebuggerOnStart: false,
      // Flattened sessions: one socket, `sessionId` on every message. This is
      // what makes the single-socket multiplex in `transport.mjs` work.
      flatten: true,
    });
    // The adapter needs this list to build its tab table.
    return attachAll();
  }

  /**
   * Attach every page target that exists right now.
   *
   * The auto-attach event only fires for targets that appear *after* it is set,
   * so a page already open when the session starts would otherwise never be
   * adopted. Reconciling here is what closes that gap.
   *
   * @returns {Promise<Array<{targetId: string, sessionId: string}>>}
   */
  async function attachAll() {
    const { targetInfos } = /** @type {{targetInfos: Array<any>}} */ (
      await transport.send("Target.getTargets")
    );
    const attached = [];
    for (const info of targetInfos ?? []) {
      if (info?.type !== TAB_TARGET_TYPE) continue;
      const sessionId = await attach(info.targetId);
      const state = tabs.get(info.targetId);
      if (state) {
        state.url = info.url ?? "";
        state.title = info.title ?? "";
      }
      attached.push({ targetId: info.targetId, sessionId });
    }
    return attached;
  }

  /**
   * Attach one target, memoising the session.
   *
   * @param {string} targetId
   * @returns {Promise<string>} the sessionId
   */
  async function attach(targetId) {
    const existing = tabs.get(targetId);
    if (existing?.attached && existing.sessionId) return existing.sessionId;

    if (!existing) {
      tabs.set(targetId, {
        targetId,
        attached: false,
        alive: true,
        url: "",
        title: "",
        type: TAB_TARGET_TYPE,
      });
    }
    const state = /** @type {TabState} */ (tabs.get(targetId));

    const { sessionId } = /** @type {{sessionId: string}} */ (
      await transport.send("Target.attachToTarget", { targetId, flatten: true })
    );
    state.sessionId = sessionId;
    state.attached = true;
    state.alive = true;
    bySession.set(sessionId, targetId);
    emit("attached", { targetId, sessionId });
    return sessionId;
  }

  /**
   * @param {string} targetId
   */
  async function detach(targetId) {
    const state = tabs.get(targetId);
    if (!state?.sessionId) return;
    await transport
      .send("Target.detachFromTarget", { sessionId: state.sessionId })
      .catch(() => undefined);
    bySession.delete(state.sessionId);
    state.attached = false;
    delete state.sessionId;
    emit("detached", { targetId });
  }

  /** @param {string} targetId */
  async function closeTarget(targetId) {
    await transport.send("Target.closeTarget", { targetId }).catch(() => undefined);
    const state = tabs.get(targetId);
    if (state?.sessionId) bySession.delete(state.sessionId);
    tabs.delete(targetId);
    emit("closed", { targetId });
  }

  /** @param {string} targetId */
  async function activateTarget(targetId) {
    await transport.send("Target.activateTarget", { targetId });
  }

  /**
   * @param {string} url
   * @returns {Promise<string>} the new targetId
   */
  async function createTarget(url) {
    const { targetId } = /** @type {{targetId: string}} */ (
      await transport.send("Target.createTarget", { url })
    );
    // Attach immediately. Today `createTab` creates a target that is never
    // attached, so every subsequent call still talks to tab 1.
    await attach(targetId);
    return targetId;
  }

  /**
   * @param {string} targetId
   * @returns {string} the sessionId, or "" when the target is not attached
   */
  function sessionFor(targetId) {
    return tabs.get(targetId)?.sessionId ?? "";
  }

  /**
   * @param {string} sessionId
   * @returns {string} the targetId, or "" when unknown
   */
  function targetFor(sessionId) {
    return bySession.get(sessionId) ?? "";
  }

  /** @returns {TabState[]} every known page target, attached or not */
  function listTabs() {
    return [...tabs.values()];
  }

  /** @param {string} targetId @returns {TabState | undefined} */
  function tab(targetId) {
    return tabs.get(targetId);
  }

  /**
   * A tab is usable only if it is attached and has not crashed or detached.
   * @param {string} targetId
   */
  function isAlive(targetId) {
    const state = tabs.get(targetId);
    return !!state && state.attached && state.alive;
  }

  // --- lifecycle events ---------------------------------------------------

  // A NEW target. `sessionId` is present because auto-attach is flattened: the
  // browser has already attached it, so we adopt the session rather than
  // issuing a second `attachToTarget`.
  transport.on("Target.attachedToTarget", (params, sessionId) => {
    const targetId = String(params?.targetId ?? "");
    if (!targetId) return;
    const type = String(params?.targetInfo?.type ?? TAB_TARGET_TYPE);
    if (type !== TAB_TARGET_TYPE) return; // workers/iframes are not tabs
    tabs.set(targetId, {
      targetId,
      sessionId: sessionId ?? params?.sessionId,
      attached: true,
      alive: true,
      url: String(params?.targetInfo?.url ?? ""),
      title: String(params?.targetInfo?.title ?? ""),
      type,
    });
    if (sessionId) bySession.set(sessionId, targetId);
    emit("created", { targetId });
  });

  transport.on("Target.targetCreated", (params) => {
    const info = params?.targetInfo;
    const targetId = String(info?.targetId ?? "");
    if (!targetId || info?.type !== TAB_TARGET_TYPE) return;
    if (tabs.has(targetId)) return; // already adopted by attachedToTarget
    tabs.set(targetId, {
      targetId,
      attached: false,
      alive: true,
      url: String(info?.url ?? ""),
      title: String(info?.title ?? ""),
      type: TAB_TARGET_TYPE,
    });
    emit("created", { targetId });
  });

  transport.on("Target.targetInfoChanged", (params) => {
    const targetId = String(params?.targetInfo?.targetId ?? "");
    const state = tabs.get(targetId);
    if (!state) return;
    state.url = String(params?.targetInfo?.url ?? state.url);
    state.title = String(params?.targetInfo?.title ?? state.title);
    emit("changed", { targetId });
  });

  transport.on("Target.targetDestroyed", (params) => {
    const targetId = String(params?.targetId ?? "");
    const state = tabs.get(targetId);
    if (state?.sessionId) bySession.delete(state.sessionId);
    tabs.delete(targetId);
    emit("closed", { targetId });
  });

  // A detach must mark the tab DEAD, not merely un-attach it: the next command
  // would otherwise be routed to a session id that no longer exists, and the
  // adapter would read whatever page the id happens to resolve to.
  transport.on("Target.detachedFromTarget", (params, sessionId) => {
    const targetId = String(params?.targetId ?? bySession.get(String(sessionId)) ?? "");
    if (!targetId) return;
    const state = tabs.get(targetId);
    if (state) {
      state.attached = false;
      state.alive = false;
      delete state.sessionId;
    }
    emit("detached", { targetId });
  });

  transport.on("Inspector.targetCrashed", (_params, sessionId) => {
    const targetId = bySession.get(String(sessionId));
    if (!targetId) return;
    const state = tabs.get(targetId);
    if (state) {
      state.alive = false;
      state.attached = false;
    }
    emit("crashed", { targetId });
  });

  return {
    start,
    attach,
    attachAll,
    detach,
    closeTarget,
    activateTarget,
    createTarget,
    sessionFor,
    targetFor,
    listTabs,
    tab,
    isAlive,
    on,
  };
}
