/**
 * browser-open-intent.test.ts
 *
 * "Can you please open the browser for me" must grant the deep_browser
 * profile (which carries browser_open) — the bare conversational phrasing
 * scores on the G4 browser signals, not only on URL/site/download patterns.
 *
 * The floating workspace deliberately renders NOTHING while the browser is
 * stopped: the user starts the browser themselves and the agent drives it, so
 * a manual "Open browser" button was an affordance for an action the product
 * does not offer from the UI.
 *
 * RUN: node --import tsx --test tests/browser-open-intent.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { buildEditorTools } from "../src/features/editor/ai/tools/registry";
import {
	planCapabilities,
	planRequest,
} from "../src/features/editor/ai/tools/capability-planner";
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
	// The browser is opened outside this panel. The stopped-state card and its
	// "Open browser" button were removed, so the agent must still be the only
	// way an open happens from inside the workspace.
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
