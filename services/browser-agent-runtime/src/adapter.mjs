// BrowserUsePiAdapter — the ONLY browser-operation layer for Agent X.
//
// Agent X (ToolLoopAgent) decides *what* to do; this adapter does *how*:
// navigation, observation, click/type/press/scroll, tabs, downloads,
// takeover. It holds no model, no planner, no conversation and no editor
// access. It speaks CDP on one side and the Octavius stdio protocol on the
// other (see index.mjs).
import { createCdp } from "./cdp.mjs";
import { SCRAPER_SOURCE, buildObservation, detectAuthState, sanitizeElementId } from "./observe.mjs";

export const PRESS_ALLOWLIST = new Set([
  "Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
  "PageUp", "PageDown", "Home", "End",
]);
export const MAX_SCROLL_DELTA = 2000;

export function assertTopLevelUrl(url) {
  const value = String(url ?? "").trim();
  let parsed;
  try { parsed = new URL(value); } catch { throw new Error("NAVIGATION_FAILED"); }
  if (parsed.protocol !== "https:") throw new Error("NAVIGATION_BLOCKED");
  const host = parsed.hostname.toLowerCase();
  if (["localhost", "ip6-localhost", "0.0.0.0", "::1"].includes(host)) throw new Error("NAVIGATION_BLOCKED");
  if (/^(127|10|192\.168|169\.254)\./.test(host)) throw new Error("NAVIGATION_BLOCKED");
  if (/^172\.(1[6-9]|2\d|3[01])\./.test(host)) throw new Error("NAVIGATION_BLOCKED");
  if (/^(javascript|file|data|blob):/i.test(value)) throw new Error("NAVIGATION_BLOCKED");
  return value;
}

export class BrowserUsePiAdapter {
  constructor() {
    this.cdp = createCdp();
    this.session = null;
    this.tabs = new Map(); // tabId -> { targetId, pageState, owner, prev }
    this.activeTabId = null;
    this.owner = "agent";
    this.downloads = new Map(); // downloadId -> record
    this.requestToDownload = new Map(); // toolRequestId -> downloadId
  }

  async openSession({ sessionId, surfaceId, profileId, cdpUrl, downloadPath }) {
    this.session = { sessionId, surfaceId, profileId, downloadPath };
    const endpoint = new URL(cdpUrl);
    const targets = await fetch(`http://${endpoint.host}/json/list`).then((r) => r.json());
    const pages = targets.filter((t) => t.type === "page");
    if (!pages.length) throw new Error("BROWSER_NOT_READY");
    const first = pages[0];
    await this.cdp.connect(first.webSocketDebuggerUrl, (m) => this.#onEvent(m));
    await Promise.all([
      this.cdp.send("Page.enable"), this.cdp.send("Runtime.enable"),
      this.cdp.send("DOM.enable"), this.cdp.send("Accessibility.enable"),
      this.cdp.send("Network.enable"),
    ]);
    await this.cdp.send("Browser.setDownloadBehavior", { behavior: "allow", downloadPath, eventsEnabled: true });
    const tabId = "t1";
    this.tabs.set(tabId, { targetId: first.id, pageState: 0, owner: "agent", prev: null });
    this.activeTabId = tabId;
    for (const p of pages.slice(1)) {
      const id = `t${this.tabs.size + 1}`;
      this.tabs.set(id, { targetId: p.id, pageState: 0, owner: "agent", prev: null });
    }
    return this.observe(this.activeTabId);
  }

  #onEvent(message) {
    if (message.method === "Browser.downloadWillBegin" || message.method === "Page.downloadWillBegin") {
      const guid = message.params?.guid ?? `download-${Date.now()}`;
      this.downloads.set(guid, {
        id: guid, filename: message.params?.suggestedFilename ?? "download",
        status: "downloading", url: message.params?.url ?? null,
      });
    }
    if (message.method === "Browser.downloadProgress") {
      const cur = this.downloads.get(message.params?.guid);
      if (cur) {
        cur.status = message.params?.state ?? cur.status;
        if (cur.status === "completed") cur.path = message.params?.filePath ?? null;
      }
    }
    if (message.method === "Page.frameNavigated" && message.params?.frame?.parentId === undefined) {
      const tab = this.tabs.get(this.activeTabId);
      if (tab) tab.pageState += 1;
    }
  }

  async #evaluate(expression) {
    const result = await this.cdp.send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (result.exceptionDetails) throw new Error("NAVIGATION_FAILED");
    return result.result?.value;
  }

  async waitReady(timeoutMs = 10000) {
    const deadline = Date.now() + timeoutMs;
    for (;;) {
      const state = await this.#evaluate("document.readyState");
      if (state === "complete" || state === "interactive") return;
      if (Date.now() > deadline) throw new Error("ACTION_TIMEOUT");
      await new Promise((r) => setTimeout(r, 100));
    }
  }

  #tab(tabId) {
    const tab = this.tabs.get(tabId ?? this.activeTabId);
    if (!tab) throw new Error("TAB_NOT_FOUND");
    return tab;
  }

  #checkRef(ref, tab, tabId) {
    // Stale-reference guard: element refs die on navigation (pageState bump).
    if (ref?.pageStateId && ref.pageStateId !== `page-${tab.pageState}`) {
      const err = new Error("STALE_ELEMENT");
      err.code = "STALE_ELEMENT";
      throw err;
    }
    void tabId;
  }

  async observe(tabId) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    await this.#evaluate(`if (!window.__octaviusUserInputBound) { window.__octaviusUserInput = false; document.addEventListener('pointerdown', (e) => { if (e.isTrusted) window.__octaviusUserInput = true; }, true); document.addEventListener('keydown', (e) => { if (e.isTrusted) window.__octaviusUserInput = true; }, true); window.__octaviusUserInputBound = true; } true`);
    if (await this.#evaluate("window.__octaviusUserInput === true")) { this.owner = "user"; tab.owner = "user"; }
    const value = await this.#evaluate(SCRAPER_SOURCE);
    const obs = buildObservation({
      session: this.session, tab: { id }, page: { id: `page-${tab.pageState}`, owner: this.owner },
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
  // Unlike observe() (interactive elements WITHOUT destinations), this
  // returns resolved hrefs plus per-link block context so the caller can
  // build search cards without screenshot interpretation. Credential values
  // never appear here (anchors only, no inputs).
  async links(tabId) {
    const id = tabId ?? this.activeTabId;
    this.#tab(id);
    const value = await this.#evaluate(`(() => {
      const out = [];
      for (const a of document.querySelectorAll('a[href]')) {
        if (out.length >= 80) break;
        const href = a.href;
        const text = (a.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, 200);
        if (!href || !text) continue;
        const block = a.closest('div,li,article,section');
        const context = ((block ? block.innerText : text) ?? '').replace(/\\s+/g, ' ').trim().slice(0, 400);
        out.push({ text, href, context });
      }
      return out;
    })()`);
    return Array.isArray(value) ? value : [];
  }

  // GATE 9: bounded structural page source for Makra extraction. Read-only
  // snapshot (outerHTML + rendered text); never navigates, never inputs.
  // Credential values cannot appear: input value attributes are stripped
  // (mirroring observe()'s credential exclusion) and innerText never
  // includes field contents.
  async pageSource(tabId) {
    const id = tabId ?? this.activeTabId;
    this.#tab(id);
    const value = await this.#evaluate(`(() => {
      const html = (document.documentElement?.outerHTML ?? '').replace(/\\svalue="[^"]*"/gi, '');
      const text = (document.body?.innerText ?? '').replace(/\\s+/g, ' ').trim();
      return {
        url: location.href, title: document.title,
        html: html.slice(0, 500000), htmlTruncated: html.length > 500000,
        text: text.slice(0, 100000), textTruncated: text.length > 100000,
      };
    })()`);
    return value ?? { url: "", title: "", html: "", text: "" };
  }

  async navigate(tabId, url) {
    const safe = assertTopLevelUrl(url);
    const id = tabId ?? this.activeTabId;
    await this.cdp.send("Page.navigate", { url: safe });
    await this.waitReady();
    const tab = this.#tab(id);
    tab.pageState += 1;
    return this.observe(id);
  }
  async back(tabId) { await this.cdp.send("Page.goBack"); await this.waitReady(); return this.observe(tabId); }
  async forward(tabId) { await this.cdp.send("Page.goForward"); await this.waitReady(); return this.observe(tabId); }
  async reload(tabId) { await this.cdp.send("Page.reload"); await this.waitReady(); return this.observe(tabId); }

  async click(tabId, elementId, ref) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    if (ref) this.#checkRef(ref, tab, id);
    const clean = sanitizeElementId(elementId);
    const ok = await this.#evaluate(`(() => { const n = document.querySelector('[data-octavius-ref="${clean}"]'); if (!n) return false; n.click(); return true; })()`);
    if (!ok) throw new Error("ELEMENT_NOT_FOUND");
    await this.waitReady();
    return this.observe(id);
  }

  async type(tabId, elementId, text, ref) {
    const id = tabId ?? this.activeTabId;
    const tab = this.#tab(id);
    if (ref) this.#checkRef(ref, tab, id);
    const clean = sanitizeElementId(elementId);
    const ok = await this.#evaluate(`(() => { const n = document.querySelector('[data-octavius-ref="${clean}"]'); if (!n) return false; if (n.type === 'password') return 'CREDENTIAL_BLOCKED'; const d = (n instanceof HTMLTextAreaElement ? Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set : Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set); if (!d) return false; d.call(n, ${JSON.stringify(String(text).slice(0, 10000))}); n.dispatchEvent(new Event('input', { bubbles: true })); n.dispatchEvent(new Event('change', { bubbles: true })); return true; })()`);
    if (ok === "CREDENTIAL_BLOCKED") { const e = new Error("CREDENTIAL_FIELD_BLOCKED"); e.code = "ACTION_NOT_ALLOWED"; throw e; }
    if (!ok) throw new Error("ELEMENT_NOT_FOUND");
    return this.observe(id);
  }

  async press(key) {
    if (!PRESS_ALLOWLIST.has(key)) { const e = new Error("KEY_NOT_ALLOWED"); e.code = "ACTION_NOT_ALLOWED"; throw e; }
    await this.cdp.send("Input.dispatchKeyEvent", { type: "keyDown", key, code: key });
    await this.cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key, code: key });
    return this.observe();
  }

  async scroll(deltaX, deltaY) {
    const dx = Math.max(-MAX_SCROLL_DELTA, Math.min(MAX_SCROLL_DELTA, Number(deltaX) || 0));
    const dy = Math.max(-MAX_SCROLL_DELTA, Math.min(MAX_SCROLL_DELTA, Number(deltaY) || 0));
    await this.#evaluate(`window.scrollBy(${dx}, ${dy}); true`);
    return this.observe();
  }

  async createTab(url) {
    const safe = url ? assertTopLevelUrl(url) : "about:blank";
    const created = await this.cdp.send("Target.createTarget", { url: safe });
    const id = `t${this.tabs.size + 1}`;
    this.tabs.set(id, { targetId: created.targetId, pageState: 0, owner: this.owner, prev: null });
    this.activeTabId = id;
    return this.observe(id);
  }
  listTabs() { return [...this.tabs.keys()]; }
  async switchTab(tabId) {
    if (!this.tabs.has(tabId)) throw new Error("TAB_NOT_FOUND");
    this.activeTabId = tabId;
    return this.observe(tabId);
  }
  async closeTab(tabId) {
    const tab = this.#tab(tabId);
    await this.cdp.send("Target.closeTarget", { targetId: tab.targetId }).catch(() => undefined);
    this.tabs.delete(tabId);
    if (!this.tabs.size) { this.activeTabId = null; return null; }
    this.activeTabId = [...this.tabs.keys()][0];
    return this.observe(this.activeTabId);
  }

  async requestDownload(url, filename, toolRequestId) {
    const safe = assertTopLevelUrl(url);
    const previous = new Set(this.downloads.keys());
    void this.cdp.send("Page.navigate", { url: safe }).catch(() => undefined);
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
  downloadStatus(id) { return this.downloads.get(id) ?? null; }

  takeControl() { this.owner = "user"; }
  pause() { this.owner = "user"; }
  resume() { this.owner = "agent"; const t = this.#tab(this.activeTabId); if (t) t.pageState += 1; }
  async resetInputFlag() { await this.#evaluate("window.__octaviusUserInput = false; true").catch(() => undefined); }
  close() { this.cdp.close(); }
  get connected() { return this.cdp.connected(); }
}
