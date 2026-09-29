/**
 * browser-open-intent.test.ts
 *
 * "Can you please open the browser for me" must grant the deep_browser
 * profile (which carries browser_open) — the bare conversational phrasing
 * scores on the G4 browser signals, not only on URL/site/download patterns.
 * And the floating browser workspace must offer a manual Open entry when the
 * browser is not running instead of rendering nothing.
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
import { TOOL_PROFILES } from "../src/features/editor/ai/tools/tool-profiles";
import { buildEditorTools } from "../src/features/editor/ai/tools/registry";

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

test("OPEN-INTENT: the workspace offers Open when the browser is stopped", () => {
	// Regression for `if (!status?.running) return null` sitting above the
	// only rendered Open button: with the browser closed the component
	// rendered NOTHING, so neither the user nor the agent's status read
	// could ever trigger an open from the UI.
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.ok(
		!/if\s*\(!status\?\.running\)\s*return null;/.test(src),
		"the window must not bail out with bare `return null` before an Open entry",
	);
	assert.ok(
		src.includes("Open browser"),
		"a stopped browser must render an Open entry",
	);
});
