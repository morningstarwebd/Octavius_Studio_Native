/**
 * browser-open-intent.test.ts
 *
 * "Can you please open the browser for me" must grant the deep_browser
 * profile (which carries browser_open) — the bare conversational phrasing
 * scores on the G4 browser signals, not only on URL/site/download patterns.
 *
 * The floating workspace deliberately renders NOTHING while the browser is
 * stopped, and still offers no manual "Open browser" button: the agent opens it.
 * What these tests now pin down is the *way* the panel learns it is open. It
 * used to hydrate `status()` once and trust the answer, which left a panel that
 * mounted before Agent X's first `browser_open` rendering `null` for the rest of
 * the session while native created, placed, focused and drove a browser the user
 * could not see. Visibility is event-driven now.
 *
 * RUN: node --import tsx --test tests/browser-open-intent.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
	planCapabilities,
	planRequest,
} from "../src/features/editor/ai/tools/capability-planner";
import { buildEditorTools } from "../src/features/editor/ai/tools/registry";
import { TOOL_PROFILES } from "../src/features/editor/ai/tools/tool-profiles";

const UTTERANCE = "Can you please open the browser for me";

test("OPEN-INTENT: a bare open-the-browser request grants deep_browser", () => {
	const plan = planCapabilities(UTTERANCE, null);
	assert.ok(
		plan.profiles.includes("deep_browser"),
		`expected deep_browser in ${JSON.stringify(plan.profiles)} (${plan.reasons.join("; ")})`,
	);
});

test("OPEN-INTENT: the granted tools include browser_open", () => {
	const tools = buildEditorTools();
	const { activeTools } = planRequest(UTTERANCE, null, tools);
	assert.ok(
		activeTools?.includes("browser_open"),
		"browser_open must be callable for an open-the-browser request",
	);
	assert.ok(
		TOOL_PROFILES.deep_browser.includes("browser_open"),
		"deep_browser must carry browser_open",
	);
});

test("OPEN-INTENT: a stopped browser renders no manual Open affordance", () => {
	// The agent is the only thing that opens the browser. The stopped-state card
	// and its "Open browser" button stay gone.
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.ok(
		!/Open browser/.test(src),
		"the manual Open button must not come back — the user opens the browser",
	);
	assert.ok(
		!/Browser stopped\./.test(src),
		"the stopped-state prompt must not come back",
	);
	assert.ok(
		/if\s*\(!status\?\.running\)\s*\{\s*return null;\s*\}/.test(src),
		"a stopped browser must return null, not render some other surface",
	);
});

test("VISIBILITY: the panel learns the browser opened from the host, not a snapshot", () => {
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.match(
		src,
		/browserService\.listenHostState\(/,
		"the panel must subscribe to the host lifecycle — a one-shot status() is exactly what went stale",
	);
	assert.match(
		src,
		/applyHostState\(current,\s*host\)/,
		"the host's liveness is what drives `running`, via the tested reducer",
	);
	assert.match(
		src,
		/setHidden\(false\)/,
		"an agent-triggered open must reveal a panel the user had hidden",
	);
	// The hook only wires its observer once the element exists, so `running` has
	// to be part of `enabled`: otherwise the effect ran while the surface was
	// unmounted, `surfaceRef.current` was null, deps never changed, and the child
	// window was never told where to paint even after the panel appeared.
	assert.match(
		src,
		/shouldReportSurface\(\{[^}]*running:\s*Boolean\(status\?\.running\)/,
		"surface reporting must be gated on the panel actually being renderable",
	);
	assert.match(
		src,
		/useEmbeddedBrowserSurface\(/,
		"the surface hook is what reports the rectangle to native",
	);
});

test("VISIBILITY: native announces the embedded host lifecycle on every edge", () => {
	const rust = readFileSync("../desktop/src-tauri/src/lib.rs", "utf8");
	assert.match(rust, /octavius:\/\/browser-host-state/);
	const emissions = rust.match(/emit_browser_host_state\(/g) ?? [];
	assert.ok(
		emissions.length >= 5,
		`expected the helper plus open/close/show-hide/destroy to announce state, saw ${emissions.length}`,
	);
});
