import { createInterface } from "node:readline";
import { BrowserUsePiAdapter } from "./adapter.mjs";

const protocolVersion = "1.1";
const adapter = new BrowserUsePiAdapter();
let actionInFlight = null;

function respond(type, requestId, payload = {}) {
  process.stdout.write(`${JSON.stringify({ type, requestId, ...payload })}\n`);
}
function fail(requestId, code, message) {
  respond("operation.error", requestId, { code, message });
}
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
  try { return await adapter.observe(tabOf(null)); }
  catch { return await adapter.observe(); }
}

async function handle(request) {
  const t = request.type;
  if (t === "hello") {
    return respond("hello.ok", request.requestId, {
      protocolVersion,
      capabilities: ["navigate", "observe", "click", "type", "press", "scroll", "tabs", "download", "takeover", "resume"],
    });
  }
  if (t === "session.open") {
    try {
      const observation = await adapter.openSession(request);
      respond("operation.ok", request.requestId, { observation });
    } catch (error) { fail(request.requestId, "BROWSER_NOT_READY", error.message); }
    return;
  }
  if (t === "session.close") {
    const observation = await safeObservation().catch(() => null);
    adapter.close();
    respond("operation.ok", request.requestId, { observation });
    return;
  }
  if (t === "session.status") {
    respond("operation.ok", request.requestId, { observation: await safeObservation() });
    return;
  }
  try {
    if (t === "page.navigate") {
      try { respond("operation.ok", request.requestId, { observation: await adapter.navigate(tabOf(request), request.url) }); }
      catch (error) { fail(request.requestId, error.message === "NAVIGATION_BLOCKED" ? "NAVIGATION_BLOCKED" : "NAVIGATION_FAILED", error.message); }
      return;
    }
    if (t === "page.back") return respond("operation.ok", request.requestId, { observation: await adapter.back(tabOf(request)) });
    if (t === "page.forward") return respond("operation.ok", request.requestId, { observation: await adapter.forward(tabOf(request)) });
    if (t === "page.reload") return respond("operation.ok", request.requestId, { observation: await adapter.reload(tabOf(request)) });
    if (t === "page.observe") return respond("operation.ok", request.requestId, { observation: await adapter.observe(tabOf(request)) });
    // GATE 9: read-only structural page source (outerHTML + rendered text)
    // for structured extraction. No navigation, no input, no credentials.
    if (t === "page.source") {
      try { return respond("operation.ok", request.requestId, { source: await adapter.pageSource(tabOf(request)) }); }
      catch (error) { return fail(request.requestId, "EXTRACTION_UNAVAILABLE", error.message); }
    }
    // GATE 8: structural link extraction (resolved hrefs + block context)
    // for browser-grounded search cards. Read-only; no navigation.
    if (t === "page.links") {
      try { return respond("operation.ok", request.requestId, { links: await adapter.links(tabOf(request)) }); }
      catch (error) { return fail(request.requestId, "EXTRACTION_UNAVAILABLE", error.message); }
    }
    if (t === "input.click") {
      try {
        const observation = await adapter.click(tabOf(request), request.element_id ?? request.elementId, request.ref ?? null);
        return respond("operation.ok", request.requestId, { observation });
      } catch (error) {
        if (error.code === "STALE_ELEMENT" || error.message === "STALE_ELEMENT") return fail(request.requestId, "STALE_ELEMENT", "Element reference is stale — observe again");
        return fail(request.requestId, "ELEMENT_NOT_FOUND", "Element not found");
      }
    }
    if (t === "input.type") {
      try {
        const observation = await adapter.type(tabOf(request), request.element_id ?? request.elementId, request.text, request.ref ?? null);
        return respond("operation.ok", request.requestId, { observation });
      } catch (error) {
        if (error.code === "ACTION_NOT_ALLOWED") return fail(request.requestId, "ACTION_NOT_ALLOWED", error.message);
        if (error.code === "STALE_ELEMENT" || error.message === "STALE_ELEMENT") return fail(request.requestId, "STALE_ELEMENT", "Element reference is stale — observe again");
        return fail(request.requestId, "ELEMENT_NOT_FOUND", "Element not found");
      }
    }
    if (t === "input.press") {
      try { return respond("operation.ok", request.requestId, { observation: await adapter.press(request.key) }); }
      catch (error) { return fail(request.requestId, "ACTION_NOT_ALLOWED", error.message); }
    }
    if (t === "input.scroll") {
      return respond("operation.ok", request.requestId, {
        observation: await adapter.scroll(request.delta_x ?? request.deltaX, request.delta_y ?? request.deltaY),
      });
    }
    if (t === "tab.create") return respond("operation.ok", request.requestId, { observation: await adapter.createTab(request.url), tabs: adapter.listTabs() });
    if (t === "tab.list") return respond("operation.ok", request.requestId, { observation: await safeObservation(), tabs: adapter.listTabs() });
    if (t === "tab.switch") {
      try { return respond("operation.ok", request.requestId, { observation: await adapter.switchTab(request.tab_id ?? request.tabId), tabs: adapter.listTabs() }); }
      catch { return fail(request.requestId, "TAB_NOT_FOUND", "Tab not found"); }
    }
    if (t === "tab.close") {
      const observation = await adapter.closeTab(request.tab_id ?? request.tabId).catch(() => null);
      return respond("operation.ok", request.requestId, { observation, tabs: adapter.listTabs() });
    }
    if (t === "session.take_control") { adapter.takeControl(); return respond("operation.ok", request.requestId, { observation: await safeObservation() }); }
    if (t === "session.resume") { adapter.resume(); await adapter.resetInputFlag(); return respond("operation.ok", request.requestId, { observation: await safeObservation() }); }
    if (t === "session.pause") { adapter.pause(); return respond("operation.ok", request.requestId, { observation: await safeObservation() }); }
    if (t === "download.request") {
      try {
        const download = await adapter.requestDownload(request.url, request.filename, request.requestId);
        return respond("operation.ok", request.requestId, { observation: await safeObservation(), download });
      } catch (error) { return fail(request.requestId, error.message === "NAVIGATION_BLOCKED" ? "NAVIGATION_BLOCKED" : "DOWNLOAD_FAILED", error.message); }
    }
    if (t === "download.status") {
      return respond("operation.ok", request.requestId, {
        observation: await safeObservation(),
        download: adapter.downloadStatus(request.download_id ?? request.downloadId) ?? null,
      });
    }
  } catch (error) {
    return fail(request.requestId, "BROWSER_PROTOCOL_ERROR", error instanceof Error ? error.message : String(error));
  }
  fail(request.requestId, "ACTION_NOT_ALLOWED", "Unsupported browser operation");
}

const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
for await (const line of input) {
  if (!line.trim()) continue;
  let request;
  try { request = JSON.parse(line); } catch { continue; }
  actionInFlight = request.requestId;
  try { await handle(request); }
  catch (error) { fail(request.requestId, "BROWSER_PROTOCOL_ERROR", error instanceof Error ? error.message : String(error)); }
  actionInFlight = null;
}
adapter.close();
process.exit(0);
