// Multi-tab regression tests for `adapter.mjs`.
//
// The lie this file exists to kill (D1):
//
//   `switchTab` used to flip a variable and then call `observe()`, which sent
//   `Runtime.evaluate` down one socket welded to `pages[0]`. Switching to tab 2
//   therefore returned **tab 1's page model** — and the tab strip, which is
//   driven by that model, showed the wrong tab's title and url.
//
// Every test here asserts the CDP call *carries the switched tab's sessionId*,
// because that is the mechanism; asserting only the returned url would pass
// against a broken adapter that happened to be handed the right answer.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createFakeCdp } from "./harness.mjs";
import { assertTopLevelUrl } from "../src/adapter.mjs";

const ADAPTER_URL = new URL("../src/adapter.mjs", import.meta.url).href;

/**
 * A fake that models two live tabs, each with its own page state.
 *
 * `Runtime.evaluate` is answered per session, so a call carrying the wrong
 * sessionId produces a *different* answer rather than an error. That is what
 * makes the regression detectable instead of accidentally passing.
 */
async function twoTabs() {
  /**
 * `navToken` models the outgoing-document stamp the navigation wait compares
 * against; it is absent on a document that has never been stamped.
 * @type {Record<string, {location: string, document: {title: string, readyState: string}, navToken?: string | null}>}
 */
  const documents = {
    "sess-T1": { location: "https://one.example/", document: { title: "One", readyState: "complete" } },
    "sess-T2": { location: "https://two.example/", document: { title: "Two", readyState: "complete" } },
  };
  /** @type {any} */
  const transport = createFakeCdp({
    responses: {
      "Target.getTargets": () => ({
        targetInfos: [
          { targetId: "T1", type: "page", url: "https://one.example/", title: "One" },
          { targetId: "T2", type: "page", url: "https://two.example/", title: "Two" },
          { targetId: "W1", type: "worker", url: "", title: "" },
        ],
      }),
      "Target.attachToTarget": (/** @type {any} */ params) => ({
        sessionId: `sess-${String(params.targetId)}`,
      }),
      // The three L2 perception calls. Present so a ref can actually be minted:
      // the D2 tests need a real ref before they can assert that a stale one is
      // refused, and a fake with no AX tree hands back an empty element list,
      // which would make those tests pass for the wrong reason.
      "Accessibility.getFullAXTree": () => ({
        nodes: [
          {
            nodeId: "1",
            role: { value: "RootWebArea" },
            name: { value: "Page" },
            backendDOMNodeId: 10,
            childIds: ["2"],
          },
          {
            nodeId: "2",
            role: { value: "button" },
            name: { value: "Continue" },
            backendDOMNodeId: 20,
            parentId: "1",
            childIds: [],
          },
        ],
      }),
      "DOM.getDocument": () => ({ root: { nodeId: 1 } }),
      "DOM.querySelectorAll": () => ({ nodeIds: [10, 20] }),
      "DOM.describeNode": () => ({ node: { nodeName: "BUTTON", attributes: [] } }),
      "DOM.getBoxModel": () => ({
        model: { content: [0, 0, 0, 0, 80, 0, 80, 24, 0, 24, 0, 0], width: 80, height: 24 },
      }),
      "Runtime.evaluate": (/** @type {any} */ params, /** @type {string} */ sessionId) => {
        const doc = documents[sessionId] ?? { location: "about:blank", document: { title: "", readyState: "complete" } };
        const expression = String(params?.expression ?? "");
        if (expression.includes("__octaviusUserInput === true")) return { result: { value: false } };
        // Navigation-wait token. A real navigation replaces the document, so
        // the outgoing token disappears; the fake models that on the CDP
        // command that triggers it (`Page.navigate` / `Page.goBack` /
        // `Page.reload` / `Target.createTarget` with a real url).
        // `===` must be tested BEFORE `=`: the comparison expression contains
        // "__octaviusNavToken =" as a prefix, and matching it first would
        // re-stamp the token forever so the wait could never complete.
        if (expression.includes("__octaviusNavToken ===")) {
          return { result: { value: doc.navToken != null } };
        }
        if (expression.includes("__octaviusNavToken =")) {
          doc.navToken = /__octaviusNavToken = "([^"]+)"/.exec(expression)?.[1] ?? null;
          return { result: { value: true } };
        }
        // The scraper also contains `document.readyState`, so the scraper test
        // must come FIRST or every observe would be answered with "complete".
        if (expression.includes("querySelectorAll")) {
          return {
            result: {
              value: {
                url: doc.location,
                origin: new URL(doc.location).origin,
                title: doc.document.title,
                readyState: "complete",
                text: `body of ${doc.document.title}`,
                hasPasswordField: false,
                elements: [{ id: "e0", role: "button", name: doc.document.title, enabled: true, visible: true }],
              },
            },
          };
        }
        if (expression.includes("document.readyState")) return { result: { value: doc.document.readyState } };
        if (expression.includes("scrollBy")) return { result: { value: true } };
        if (expression.includes("data-octavius-ref")) return { result: { value: true } };
        return { result: { value: true } };
      },
    },
  });
  const mod = await import(ADAPTER_URL);
  const adapter = new mod.CdpBrowserAdapter();
  // A navigation replaces the document, so the outgoing nav token must vanish.
  // Modelling that here is what lets the navigation wait mean anything.
  for (const method of ["Page.navigate", "Page.goBack", "Page.goForward", "Page.reload"]) {
    transport.setResponse(method, (/** @type {any} */ _params, /** @type {string} */ sessionId) => {
      const doc = documents[sessionId];
      if (doc) doc.navToken = null;
      return {};
    });
  }
  transport.setResponse("Target.createTarget", (/** @type {any} */ params) => {
    const targetId = `T${Object.keys(documents).length + 10}`;
    documents[`sess-${targetId}`] = {
      location: String(params?.url ?? "about:blank"),
      document: { title: "", readyState: "complete" },
      navToken: null,
    };
    return { targetId };
  });
  // Swap in the fake transport and target manager seams.
  adapter.transport = /** @type {any} */ (transport);
  const targetsMod = await import(new URL("../src/cdp/targets.mjs", import.meta.url).href);
  adapter.targets = targetsMod.createTargetManager(/** @type {any} */ (transport));
  adapter.session = { sessionId: "s1", surfaceId: "f1" };

  // Drive openSession's transport/targets wiring without a real browser.
  adapter.transport.connected = () => true;
  const originalConnect = transport.connect;
  void originalConnect;
  const originalFetch = globalThis.fetch;
  globalThis.fetch = /** @type {any} */ (async () => ({
    json: async () => ({ webSocketDebuggerUrl: "ws://127.0.0.1:1/devtools/browser/x" }),
  }));

  const observation = await adapter.openSession({
    sessionId: "s1",
    surfaceId: "f1",
    profileId: "p",
    cdpUrl: "http://127.0.0.1:1",
    downloadPath: "D:/tmp",
  });
  globalThis.fetch = originalFetch;

  return { adapter, transport, documents, observation };
}

test("openSession adopts every page target and ignores non-page targets", async () => {
  const { adapter } = await twoTabs();
  assert.deepEqual(adapter.listTabs(), ["t1", "t2"], "the worker target must not be a tab");
});

test("openSession enables the CDP domains on EACH session, not once on the socket", async () => {
  const { transport } = await twoTabs();
  for (const domain of ["Page", "Runtime", "DOM", "Accessibility", "Network"]) {
    const calls = transport.callsFor(`${domain}.enable`);
    assert.equal(calls.length, 2, `${domain}.enable must run once per tab`);
    assert.deepEqual(
      calls.map((/** @type {any} */ c) => c.sessionId).sort(),
      ["sess-T1", "sess-T2"],
      `${domain}.enable must carry each tab's own sessionId`,
    );
  }
});

test("switchTab observes the SWITCHED target, not the previously active one", async () => {
  // THE regression test for D1.
  const { adapter, transport } = await twoTabs();
  assert.equal(adapter.activeTabId, "t1");

  transport.reset();
  const observation = await adapter.switchTab("t2");

  assert.equal(adapter.activeTabId, "t2");
  assert.equal(observation.url, "https://two.example/", "switchTab returned the wrong tab's page");
  assert.equal(observation.title, "Two");

  // And prove it by mechanism, not just by the answer: every Runtime.evaluate
  // issued by this call must carry t2's session.
  const evaluates = transport.callsFor("Runtime.evaluate");
  assert.ok(evaluates.length > 0);
  for (const call of evaluates) {
    assert.equal(call.sessionId, "sess-T2", "a call was addressed to the wrong tab's session");
  }
});

test("switching back returns the first tab's own page", async () => {
  const { adapter, transport } = await twoTabs();
  await adapter.switchTab("t2");
  transport.reset();
  const back = await adapter.switchTab("t1");
  assert.equal(back.url, "https://one.example/");
  for (const call of transport.callsFor("Runtime.evaluate")) {
    assert.equal(call.sessionId, "sess-T1");
  }
});

test("switchTab rejects an unknown tab", async () => {
  const { adapter } = await twoTabs();
  await assert.rejects(() => adapter.switchTab("t99"), /TAB_NOT_FOUND/);
});

test("switchTab rejects a tab whose target has died", async () => {
  const { adapter, transport } = await twoTabs();
  // The browser tells us the renderer is gone.
  transport.emit("Inspector.targetCrashed", {}, "sess-T2");
  await assert.rejects(() => adapter.switchTab("t2"), /TAB_CRASHED/);
  // …and the active tab is untouched rather than silently moved.
  assert.equal(adapter.activeTabId, "t1");
});

test("a crash bumps that tab's pageState so its refs die", async () => {
  const { adapter, transport } = await twoTabs();
  const before = await adapter.observe("t2");
  transport.emit("Inspector.targetCrashed", {}, "sess-T2");
  const tab = adapter.tabs.get("t2");
  assert.ok(tab);
  assert.equal(tab.alive, false);
  assert.notEqual(`page-${tab.pageState}`, before.page_state_id);
});

test("a navigation in tab 2 bumps ONLY tab 2's pageState", async () => {
  // The second half of D1: today `frameNavigated` bumped `activeTabId`, so a
  // navigation in the background tab invalidated the wrong tab's refs.
  const { adapter, transport } = await twoTabs();
  const tab1 = adapter.tabs.get("t1");
  const tab2 = adapter.tabs.get("t2");
  assert.ok(tab1 && tab2);
  const before1 = tab1.pageState;
  const before2 = tab2.pageState;

  transport.emit("Page.frameNavigated", { frame: { url: "https://two.example/next" } }, "sess-T2");

  assert.equal(tab1.pageState, before1, "tab 1's pageState moved for tab 2's navigation");
  assert.equal(tab2.pageState, before2 + 1);
});

test("a SUB-frame navigation does not bump the pageState", async () => {
  // Only the main frame's document defines the page state.
  const { adapter, transport } = await twoTabs();
  const tab1 = adapter.tabs.get("t1");
  assert.ok(tab1);
  const before = tab1.pageState;
  transport.emit("Page.frameNavigated", { frame: { url: "https://ad/", parentId: "F1" } }, "sess-T1");
  assert.equal(tab1.pageState, before);
});

test("back, forward and reload all bump the pageState (D2)", async () => {
  const { adapter } = await twoTabs();
  for (const method of /** @type {const} */ (["back", "forward", "reload"])) {
    const tab = /** @type {any} */ (adapter.tabs.get("t1"));
    const before = tab.pageState;
    await /** @type {any} */ (adapter)[method]("t1");
    assert.equal(tab.pageState, before + 1, `${method} must bump the pageState`);
  }
});

test("navigate bumps the pageState and addresses the right session", async () => {
  const { adapter, transport } = await twoTabs();
  transport.reset();
  const tab = /** @type {any} */ (adapter.tabs.get("t2"));
  const before = tab.pageState;
  const observation = await adapter.navigate("t2", "https://two.example/next");
  assert.equal(tab.pageState, before + 1);
  const nav = transport.callsFor("Page.navigate");
  assert.equal(nav[0].sessionId, "sess-T2");
  assert.equal(nav[0].params.url, "https://two.example/next");
  assert.ok(observation);
});

test("createTab attaches the new target and observes the NEW tab", async () => {
  const { adapter, transport } = await twoTabs();
  transport.setResponse("Target.createTarget", () => ({ targetId: "T3" }));
  transport.reset();
  const observation = await adapter.createTab("https://three.example/");

  assert.equal(adapter.activeTabId, "t3");
  assert.deepEqual(adapter.listTabs(), ["t1", "t2", "t3"]);
  // attachToTarget must be called for the new target, before observing it.
  const order = transport.calls.filter((/** @type {any} */ c) => c.method.startsWith("Target.") || c.method === "Runtime.evaluate");
  const attachAt = order.findIndex((/** @type {any} */ c) => c.method === "Target.attachToTarget" && c.params.targetId === "T3");
  const firstEvaluateAt = order.findIndex((/** @type {any} */ c) => c.method === "Runtime.evaluate");
  assert.ok(attachAt !== -1, "the new target was never attached");
  assert.ok(attachAt < firstEvaluateAt, "observe ran before the new target was attached");
  assert.ok(observation);
});

test("press and scroll address the tab they were given", async () => {
  // Both used to call `observe()` with no tabId, so they always resolved to the
  // active tab regardless of which tab the caller meant.
  const { adapter, transport } = await twoTabs();
  transport.reset();
  await adapter.press("Enter", "t2");
  for (const call of transport.callsFor("Input.dispatchKeyEvent")) {
    assert.equal(call.sessionId, "sess-T2");
  }
  transport.reset();
  await adapter.scroll(0, 300, "t2");
  for (const call of transport.callsFor("Runtime.evaluate")) {
    assert.equal(call.sessionId, "sess-T2");
  }
});

test("closeTab picks a still-attached tab, never a dead one", async () => {
  const { adapter, transport } = await twoTabs();
  // Kill tab 1, then close tab 2: the fallback must not be the dead tab.
  transport.emit("Inspector.targetCrashed", {}, "sess-T1");
  const remaining = await adapter.closeTab("t2");
  void remaining;
  assert.equal(adapter.activeTabId, null, "no live tab remained, so none is active");
  assert.deepEqual(adapter.listTabs(), ["t1"], "the dead tab is still listed but must not be chosen");
});

test("closeTab on the last tab clears the active tab", async () => {
  const { adapter } = await twoTabs();
  await adapter.closeTab("t2");
  assert.equal(adapter.activeTabId, "t1");
  const last = await adapter.closeTab("t1");
  assert.equal(last, null);
  assert.equal(adapter.activeTabId, null);
});

test("a stale pageStateId is still rejected (D2 behaviour preserved)", async () => {
  const { adapter, transport } = await twoTabs();
  transport.reset();
  // A ref has to exist before it can be stale, so mint one the honest way.
  const perceived = await adapter.perceive({ tabId: "t1", level: 2 });
  const ref = perceived.model.interactive[0].ref;
  const tab = /** @type {any} */ (adapter.tabs.get("t1"));
  const live = `page-${tab.pageState}`;

  // The happy path still works.
  await assert.doesNotReject(() =>
    adapter.click("t1", ref, { tabId: "t1", pageStateId: live, ref }),
  );

  // The refusal became MORE precise in C17, not less. `STALE_ELEMENT` used to
  // cover both a stale page and a ref from another tab, and was jammed into the
  // message text so callers string-matched it. The three-tier ladder splits them
  // into `STALE_PAGE` and `TAB_MISMATCH` on `error.code`, and leaves `message`
  // free to be a directive the model can act on.
  await assert.rejects(
    () => adapter.click("t1", ref, { tabId: "t1", pageStateId: "page-999", ref }),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "STALE_PAGE");
      assert.match(e.message, /Perceive again/);
      return true;
    },
  );
});

test("a ref submitted for a different tab is rejected", async () => {
  const { adapter } = await twoTabs();
  await adapter.perceive({ tabId: "t1", level: 2 });
  const perceived = await adapter.perceive({ tabId: "t1", level: 2 });
  const ref = perceived.model.interactive[0].ref;
  await assert.rejects(
    () => adapter.click("t1", ref, { tabId: "t2", pageStateId: "page-0", ref }),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "TAB_MISMATCH");
      assert.match(e.message, /tab t2, not t1/);
      return true;
    },
  );
});

test("resume forces a fresh page state on EVERY tab", async () => {
  const { adapter } = await twoTabs();
  const before = [...adapter.tabs.values()].map((t) => t.pageState);
  adapter.resume();
  const after = [...adapter.tabs.values()].map((t) => t.pageState);
  assert.deepEqual(after, before.map((n) => n + 1));
  assert.equal(adapter.owner, "agent");
});

test("takeControl marks every tab as user-owned", async () => {
  const { adapter } = await twoTabs();
  adapter.takeControl();
  assert.equal(adapter.owner, "user");
  for (const tab of adapter.tabs.values()) assert.equal(tab.owner, "user");
});

test("navigation to a blocked host is refused before any CDP call", async () => {
	const { adapter, transport } = await twoTabs();
	transport.reset();
	// The security property: a refused URL never reaches the browser. The host
	// list changed when loopback was permitted (see below), but the property did
	// not, and it is the part worth locking.
	for (const url of [
		"http://10.0.0.5/", // private range
		"https://192.168.1.1/", // private range
		"https://172.20.0.1/", // private range
		"https://0.0.0.0/", // unspecified
		"http://example.com/", // not https
		"javascript:alert(1)", // script pseudo-url
		"file:///etc/passwd", // local file
		"data:text/html,<h1>x</h1>", // inline document
	]) {
		await assert.rejects(
			() => adapter.navigate("t1", url),
			/NAVIGATION_BLOCKED/,
			`${url} must be refused`,
		);
	}
	assert.equal(transport.countOf("Page.navigate"), 0, "a blocked URL reached the browser");
});

test("loopback is allowed, because the CDP channel and the fixture site live there", () => {
	// Loopback is unreachable from the network, so it is the one host that cannot
	// be an SSRF pivot. Blocking it meant the owned-Chromium CDP handshake's own
	// host was forbidden by a stricter rule than the Rust side applied, and the
	// E2E fixture site could not be driven at all.
	for (const url of [
		"http://127.0.0.1:8080/",
		"https://127.0.0.1/",
		"http://localhost:3000/",
		"http://[::1]:8080/",
	]) {
		assert.equal(
			assertTopLevelUrl(url),
			url,
			`${url} is loopback and must be allowed`,
		);
	}
});

test("http is permitted for loopback and nowhere else", () => {
	// The allowance is narrow on purpose: `http:` rides along with the loopback
	// case, and only there. If this ever passes for a routable host, the SSRF
	// boundary has been opened by accident.
	assert.equal(assertTopLevelUrl("http://127.0.0.1:9/"), "http://127.0.0.1:9/");
	assert.throws(() => assertTopLevelUrl("http://example.com/"), /NAVIGATION_BLOCKED/);
	assert.throws(() => assertTopLevelUrl("http://10.0.0.5/"), /NAVIGATION_BLOCKED/);
});

test("the worker and Rust agree on which hosts are loopback", () => {
	// The bug this exists for: the two halves of the same boundary disagreed.
	// `runtime.rs::validate_navigation_url` permits localhost and 127.x so the CDP
	// channel works; the worker blocked both. The worker half was stricter, so
	// every local navigation failed with NAVIGATION_BLOCKED and the live smoke
	// could not run at all.
	//
	// Read as source rather than reimplemented, because a reimplementation here
	// would agree with itself and prove nothing.
	const rust = readFileSync(
		new URL("../../../apps/desktop/src-tauri/src/browser/runtime.rs", import.meta.url),
		"utf8",
	);
	const start = rust.indexOf("fn validate_navigation_url");
	assert.ok(start > 0, "runtime.rs no longer has validate_navigation_url; update this test");
	// Bound the slice by the function's closing brace, not by a fixed character
	// count. A fixed width silently truncates as soon as the function grows a
	// comment or a branch, and then reports "the host is no longer mentioned" for
	// a host that is mentioned three lines further down.
	const bodyStart = rust.indexOf("{", start);
	let depth = 0;
	let end = -1;
	for (let i = bodyStart; i < rust.length; i++) {
		if (rust[i] === "{") depth++;
		else if (rust[i] === "}") {
			depth--;
			if (depth === 0) {
				end = i;
				break;
			}
		}
	}
	assert.ok(end > bodyStart, "could not bound validate_navigation_url's body");
	const block = rust.slice(start, end);

	for (const host of ['"localhost"', '"ip6-localhost"', '"::1"']) {
		assert.ok(
			block.includes(host),
			`Rust's list no longer mentions ${host}; the worker's loopback set must be updated to match`,
		);
	}
	assert.ok(
		block.includes('starts_with("127.")'),
		"Rust must still allow the whole 127.0.0.0/8 range",
	);

	// Presence of a host name is not agreement about it: a rejection list quotes
	// the same words an allow list does. This test once passed while Rust refused
	// loopback and the worker permitted it, which is precisely the drift it was
	// written to catch. So assert the direction too - loopback must be decided in
	// an allow branch that returns before the https-only rule is reached.
	const loopbackBranch = block.indexOf("is_loopback");
	const httpsRule = block.indexOf('scheme != "https"');
	assert.ok(loopbackBranch > 0, "Rust no longer special-cases loopback; update this test");
	assert.ok(
		httpsRule > loopbackBranch,
		"Rust's https-only rule now precedes its loopback branch, so loopback can " +
			"never be permitted and the two halves disagree again",
	);
});
