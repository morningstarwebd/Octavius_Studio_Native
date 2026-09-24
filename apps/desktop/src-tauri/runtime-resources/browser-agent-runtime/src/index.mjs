import { createInterface } from "node:readline";

const protocolVersion = "1.0";
let socket = null;
let nextId = 1;
const pending = new Map();
let session = null;
let activeTarget = null;
let targetSession = null;
let pageGeneration = 0;
let owner = "agent";
let actionInFlight = null;
const downloads = new Map();

function sendCdp(method, params = {}, sessionId = undefined) {
  if (!socket) return Promise.reject(new Error("BROWSER_NOT_READY"));
  const id = nextId++;
  const message = { id, method, params };
  if (sessionId) message.sessionId = sessionId;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject, timer: setTimeout(() => {
      pending.delete(id);
      reject(new Error("ACTION_TIMEOUT"));
    }, 15000) });
    socket.send(JSON.stringify(message));
  });
}

function respond(type, requestId, payload = {}) {
  process.stdout.write(`${JSON.stringify({ type, requestId, ...payload })}\n`);
}

function fail(requestId, code, message) {
  respond("operation.error", requestId, { code, message });
}

function originOf(url) {
  try { return new URL(url).origin; } catch { return ""; }
}

function assertTopLevelUrl(url) {
  const value = String(url ?? "").trim();
  let parsed;
  try { parsed = new URL(value); } catch { throw new Error("NAVIGATION_FAILED"); }
  if (parsed.protocol !== "https:") throw new Error("NAVIGATION_BLOCKED");
  const host = parsed.hostname.toLowerCase();
  if (host === "localhost" || host === "ip6-localhost" || host === "0.0.0.0" || host === "::1") throw new Error("NAVIGATION_BLOCKED");
  if (/^(127|10|192\.168|169\.254)\./.test(host)) throw new Error("NAVIGATION_BLOCKED");
  if (/^172\.(1[6-9]|2\d|3[01])\./.test(host)) throw new Error("NAVIGATION_BLOCKED");
  return value;
}

async function connectCdp(cdpUrl) {
  const endpoint = new URL(cdpUrl);
  const httpBase = `http://${endpoint.host}`;
  const targets = await fetch(`${httpBase}/json/list`).then((response) => response.json());
  const page = targets.find((target) => target.type === "page");
  if (!page?.webSocketDebuggerUrl) throw new Error("BROWSER_NOT_READY");
  socket = new WebSocket(page.webSocketDebuggerUrl);
  socket.addEventListener("message", (event) => onCdpMessage(String(event.data)));
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  activeTarget = page.id;
  await Promise.all([
    sendCdp("Page.enable"),
    sendCdp("Runtime.enable"),
    sendCdp("DOM.enable"),
    sendCdp("Accessibility.enable"),
    sendCdp("Network.enable"),
  ]);
  await sendCdp("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: session?.downloadPath, eventsEnabled: true });
  await evaluate(`window.__octaviusUserInput = false; document.addEventListener('pointerdown', (event) => { if (event.isTrusted) window.__octaviusUserInput = true; }, true); document.addEventListener('keydown', (event) => { if (event.isTrusted) window.__octaviusUserInput = true; }, true); true`);
}

function onCdpMessage(raw) {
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
  if (message.method === "Browser.downloadWillBegin" || message.method === "Page.downloadWillBegin") {
    const id = message.params?.guid ?? `download-${Date.now()}`;
    downloads.set(id, { id, filename: message.params?.suggestedFilename ?? "download", status: "downloading" });
  }
  if (message.method === "Browser.downloadProgress") {
    const id = message.params?.guid;
    const current = downloads.get(id);
    if (current) {
      current.status = message.params?.state ?? current.status;
      if (current.status === "completed") current.path = message.params?.filePath ?? null;
    }
  }
  if (message.method === "Page.frameNavigated" && message.params?.frame?.parentId === undefined) {
    pageGeneration += 1;
  }
}

async function evaluate(expression) {
  const result = await sendCdp("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (result.exceptionDetails) throw new Error("NAVIGATION_FAILED");
  return result.result?.value;
}

async function observe() {
  await evaluate(`if (!window.__octaviusUserInputBound) { window.__octaviusUserInput = false; document.addEventListener('pointerdown', (event) => { if (event.isTrusted) window.__octaviusUserInput = true; }, true); document.addEventListener('keydown', (event) => { if (event.isTrusted) window.__octaviusUserInput = true; }, true); window.__octaviusUserInputBound = true; } true`);
  const userInput = await evaluate("window.__octaviusUserInput === true");
  if (userInput) owner = "user";
  const value = await evaluate(`(() => {
    const nodes = [...document.querySelectorAll('a,button,input,textarea,select,[role="button"],[role="link"],[role="textbox"]')].slice(0, 160);
    for (const [index, node] of nodes.entries()) {
      const id = 'e' + index;
      node.setAttribute('data-octavius-ref', id);
    }
    return {
      url: location.href,
      title: document.title,
      origin: location.origin,
      text: (document.body?.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, 6000),
      elements: nodes.map((node) => ({
        id: node.getAttribute('data-octavius-ref'),
        role: node.getAttribute('role') ?? node.tagName.toLowerCase(),
        name: (node.getAttribute('aria-label') ?? node.innerText ?? node.value ?? '').replace(/\\s+/g, ' ').trim().slice(0, 160),
        value: 'value' in node ? String(node.value ?? '').slice(0, 160) : undefined,
        enabled: !node.disabled,
        visible: !!(node.offsetWidth || node.offsetHeight || node.getClientRects().length),
      })),
    };
  })()`);
  return {
    session_id: session.sessionId,
    surface_id: session.surfaceId,
    page_state_id: `page-${pageGeneration}`,
    active_tab_id: activeTarget ?? "primary",
    owner,
    url: value.url,
    origin: value.origin,
    title: value.title,
    loading: false,
    lifecycle: "ready",
    auth_state: "unknown",
    elements: value.elements,
    relevant_text: value.text,
    changed_since_previous_state: true,
  };
}

async function waitForMeaningfulState() {
  const deadline = Date.now() + 10000;
  while (Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 100));
    const value = await evaluate("document.readyState");
    if (value === "complete" || value === "interactive") return;
  }
  throw new Error("ACTION_TIMEOUT");
}

async function click(elementId) {
  return evaluate(`(() => { const node = document.querySelector('[data-octavius-ref="${String(elementId).replace(/[^a-zA-Z0-9_-]/g, "")}"]'); if (!node) return false; node.click(); return true; })()`);
}

async function type(elementId, text) {
  return evaluate(`(() => { const node = document.querySelector('[data-octavius-ref="${String(elementId).replace(/[^a-zA-Z0-9_-]/g, "")}"]'); if (!node) return false; const setter = node instanceof HTMLTextAreaElement ? Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set : Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set; if (!setter) return false; setter.call(node, ${JSON.stringify(text)}); node.dispatchEvent(new Event('input', { bubbles: true })); node.dispatchEvent(new Event('change', { bubbles: true })); return true; })()`);
}

async function handle(request) {
  const requestType = request.type;
  if (requestType === "hello") return respond("hello.ok", request.requestId, { protocolVersion, capabilities: ["navigate", "observe", "click", "type", "press", "scroll", "tabs", "download", "takeover", "resume"] });
  if (requestType === "session.open") {
    session = request;
    try {
      await connectCdp(request.cdpUrl);
      respond("operation.ok", request.requestId, { observation: await observe() });
    } catch (error) { fail(request.requestId, "BROWSER_NOT_READY", error.message); }
    return;
  }
  if (requestType === "session.close") { const observation = await safeObservation(); socket?.close(); socket = null; respond("operation.ok", request.requestId, { observation }); return; }
  if (requestType === "session.status") { respond("operation.ok", request.requestId, { observation: await safeObservation() }); return; }
  if (requestType === "page.navigate") {
    try {
      assertTopLevelUrl(request.url);
      await sendCdp("Page.navigate", { url: request.url });
      await waitForMeaningfulState();
      respond("operation.ok", request.requestId, { observation: await observe() });
    } catch (error) { fail(request.requestId, error.message === "NAVIGATION_BLOCKED" ? "NAVIGATION_BLOCKED" : "NAVIGATION_FAILED", error.message); }
    return;
  }
  if (requestType === "page.back") { await sendCdp("Page.goBack"); await waitForMeaningfulState(); respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "page.forward") { await sendCdp("Page.goForward"); await waitForMeaningfulState(); respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "page.reload") { await sendCdp("Page.reload"); await waitForMeaningfulState(); respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "page.observe") { respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "input.click") {
    const ok = await click(request.element_id ?? request.elementId);
    if (!ok) return fail(request.requestId, "ELEMENT_NOT_FOUND", "Element not found");
    await waitForMeaningfulState();
    respond("operation.ok", request.requestId, { observation: await observe() });
    return;
  }
  if (requestType === "input.type") {
    const ok = await type(request.element_id ?? request.elementId, request.text);
    if (!ok) return fail(request.requestId, "ELEMENT_NOT_FOUND", "Element not found");
    respond("operation.ok", request.requestId, { observation: await observe() });
    return;
  }
  if (requestType === "input.press") { await sendCdp("Input.dispatchKeyEvent", { type: "keyDown", key: request.key, code: request.key }); await sendCdp("Input.dispatchKeyEvent", { type: "keyUp", key: request.key, code: request.key }); respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "input.scroll") { await evaluate(`window.scrollBy(${Number(request.delta_x ?? request.deltaX) || 0}, ${Number(request.delta_y ?? request.deltaY) || 0}); true`); respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "tab.create") { await sendCdp("Target.createTarget", { url: request.url ?? "about:blank" }); respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "tab.list") { respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "session.take_control") { owner = "user"; respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "session.resume") { owner = "agent"; pageGeneration += 1; await evaluate("window.__octaviusUserInput = false"); respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "session.pause") { owner = "user"; respond("operation.ok", request.requestId, { observation: await observe() }); return; }
  if (requestType === "download.request") {
    try {
      assertTopLevelUrl(request.url);
      const previous = new Set(downloads.keys());
      void sendCdp("Page.navigate", { url: request.url }).catch(() => undefined);
      const deadline = Date.now() + 5000;
      while (Date.now() < deadline && ![...downloads.keys()].some((id) => !previous.has(id))) await new Promise((resolve) => setTimeout(resolve, 100));
      const current = [...downloads.entries()].find(([id]) => !previous.has(id))?.[1] ?? { id: `download-${Date.now()}`, filename: request.filename ?? "download", status: "requested" };
      downloads.set(current.id, current);
      respond("operation.ok", request.requestId, { observation: await safeObservation(), download: current });
    } catch (error) { fail(request.requestId, error.message === "NAVIGATION_BLOCKED" ? "NAVIGATION_BLOCKED" : "DOWNLOAD_FAILED", error.message); }
    return;
  }
  if (requestType === "download.status") { respond("operation.ok", request.requestId, { observation: await safeObservation(), download: downloads.get(request.download_id ?? request.downloadId) ?? null }); return; }
  fail(request.requestId, "ACTION_NOT_ALLOWED", "Unsupported browser operation");
}

async function safeObservation() {
  if (!socket) return { session_id: session?.sessionId ?? "", surface_id: session?.surfaceId ?? "", page_state_id: `page-${pageGeneration}`, active_tab_id: activeTarget ?? "primary", owner, url: "", origin: "", title: "", loading: false, lifecycle: "closed", auth_state: "none", elements: [], relevant_text: "", changed_since_previous_state: true };
  return observe();
}

const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
for await (const line of input) {
  if (!line.trim()) continue;
  let request;
  try { request = JSON.parse(line); } catch { continue; }
  actionInFlight = request.requestId;
  try { await handle(request); } catch (error) { fail(request.requestId, "BROWSER_PROTOCOL_ERROR", error instanceof Error ? error.message : String(error)); }
  actionInFlight = null;
}
socket?.close();
process.exit(0);
