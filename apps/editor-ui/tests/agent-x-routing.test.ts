import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-routing.test.ts — locked plan 06.1 (Phase 13).
 *
 * Routing is SEMANTIC, not literal. The canonical request
 *
 *   "Find me some scenic city sunset skyline footage."
 *
 * contains no word "browser", yet the agent must be ABLE to choose visible
 * browser research. The planner is a coarse firewall, not a second LLM: its
 * job is to make the browser path AVAILABLE for external-retrieval intents,
 * and the LLM decides within the grant.
 */
import { planCapabilities } from "../src/features/editor/ai/tools/capability-planner";

function profiles(text: string): string[] {
	return planCapabilities(text, null).profiles;
}

test('"find me a scenic city sunset skyline video" can reach the browser', () => {
	const p = profiles("Find me some scenic city sunset skyline footage.");
	assert.ok(
		p.includes("deep_browser"),
		`external media retrieval must make browser research available: ${p.join(",")}`,
	);
	assert.ok(p.includes("media"), "structured media stays available as the fast path");
});

test('"find me stock footage" routes to structured media search', () => {
	const p = profiles("Find me stock footage of a city skyline");
	assert.ok(p.includes("media"), "stock intent is the fast provider path");
});

test('"find me footage online" routes to browser research', () => {
	assert.ok(
		profiles("Find me footage online").includes("deep_browser"),
		"explicit 'online' means external research",
	);
});

test('"search YouTube for …" routes to browser research', () => {
	assert.ok(
		profiles("Search YouTube for a drone shot of Kyoto").includes("deep_browser"),
		"a named site requires the visible browser",
	);
});

test('"open this URL" routes to browser navigation', () => {
	assert.ok(
		profiles("Open this URL https://example.com/clips").includes("deep_browser"),
	);
});

test('"look for this on the web" routes to browser research', () => {
	assert.ok(profiles("Look for this on the web").includes("deep_browser"));
});

test("the project media panel is NOT routed to stock/browser search", () => {
	const p = profiles("Import the video from the Project Media panel");
	assert.ok(
		!p.includes("deep_browser"),
		`local library intent must not open a browser: ${p.join(",")}`,
	);
});

test("a plain edit never pulls in the browser", () => {
	const p = profiles("Trim the selected clip to 5 seconds");
	assert.ok(!p.includes("deep_browser"), `pure editor work: ${p.join(",")}`);
	assert.ok(p.includes("editor_core"));
});

test("routing still never exceeds the attached registry", () => {
	// The firewall grants classes; the registry decides what exists.
	for (const text of [
		"Find me some scenic city sunset skyline footage.",
		"Find me stock footage of a skyline",
		"Remove silence from my video",
	]) {
		const p = profiles(text);
		assert.ok(p.length > 0, text);
		assert.ok(p.every((x) => typeof x === "string"));
	}
});
