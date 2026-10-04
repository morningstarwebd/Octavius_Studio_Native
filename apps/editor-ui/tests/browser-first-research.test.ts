// Slice 6: browser-first web research acceptance.
//
// For: "I need one extra footage of a city skyline. Open the web and search it."
// the run must enter web-research mode: persistent visible browser ONLY.
// No Pexels API, no legacy web_search, no ephemeral browser-search helper.
// The agent stops at candidates and waits — never downloads unasked.
// Auth/Cloudflare is a hard pause on the same tab/session, never a retry loop.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
	isBrowserFirstResearchRequest,
	isWebMediaResearchRequest,
	planActiveTools,
	planCapabilities,
} from "../src/features/editor/ai/tools/capability-planner";
import {
	SYSTEM_PROMPT,
	buildEditorTools,
} from "../src/features/editor/ai/tools/registry";
import { buildBrowserTools } from "../src/features/editor/ai/tools/browser-tools";

const REQUEST =
	"I need one extra footage of a city skyline, any random city skyline. Open the web and search it.";

test("browser-first: explicit open-web + search enters visible-browser-only mode", () => {
	assert.equal(isBrowserFirstResearchRequest(REQUEST), true);
});

test("browser-first: planner grants deep_browser only (no media, no web_search)", () => {
	const plan = planCapabilities(REQUEST, null);
	assert.deepEqual(plan.profiles, ["editor_core", "deep_browser"]);
	assert.ok(!plan.profiles.includes("media"));
	assert.ok(!plan.profiles.includes("web"));
	assert.ok(!plan.profiles.includes("extract"));
});

test("browser-first: active tools exclude Pexels + ephemeral search helpers", () => {
	const names = planActiveTools(REQUEST, null);
	for (const banned of [
		"search_media",
		"preview_media",
		"get_media_details",
		"download_and_import",
		"web_search",
	]) {
		assert.ok(!names.includes(banned), `${banned} must not be callable`);
	}
	// research_extract (single-URL depth extraction) stays available: it reads
	// one explicit page the visible browser already opened, it never launches
	// the ephemeral search cycle.
	// The visible-browser tools ARE available.
	for (const required of [
		"browser_open",
		"browser_navigate",
		"browser_perceive",
		"browser_type",
		"browser_click",
		"browser_new_tab",
	]) {
		assert.ok(names.includes(required), `${required} must be callable`);
	}
});

test("browser-first: explicit Pexels request stays on the structured path", () => {
	const text = "Search Pexels for city skyline footage.";
	assert.equal(isBrowserFirstResearchRequest(text), false);
	const plan = planCapabilities(text, null);
	assert.ok(plan.profiles.includes("media"));
});

test("browser-first: bare footage ask without open-browser is not browser-first", () => {
	const text = "Find me some city skyline footage.";
	assert.equal(isBrowserFirstResearchRequest(text), false);
});

// WEB_MEDIA_RESEARCH: the production sentence that produced
// editor_core+web+deep_browser+media+extract (106 tools) and an external
// Chrome boot must enter the same visible-browser-only mode, as must every
// natural variant of "web intent + media discovery".
const WEB_MEDIA_VARIANTS = [
	// The exact production failure (no "open the browser" phrasing).
	"I need one skyline footage Go and search the web and show me the result",
	"Search the web for city skyline footage.",
	"Find city skyline footage online.",
	"Go on the web and find skyline footage.",
	"Open the browser and search for skyline videos.",
	"Look online for some city skyline clips.",
	"Find me a skyline clip from the web.",
	"Search the internet for 10 skyline video sources.",
	// Bare "stock" with explicit web intent describes WHAT, not WHERE.
	"Search the web for city skyline stock footage.",
];

for (const text of WEB_MEDIA_VARIANTS) {
	test(`web-media-research: enters visible-browser-only mode: ${text.slice(0, 48)}…`, () => {
		assert.equal(isWebMediaResearchRequest(text), true, text);
		const plan = planCapabilities(text, null);
		assert.deepEqual(plan.profiles, ["editor_core", "deep_browser"], text);
	});
}

test("web-media-research: explicit placement keeps the composition grant", () => {
	// "put the trailer on my timeline" names where the asset must END UP, so
	// the locked web + deep_browser + media composition applies (pinned by
	// GATE6-NL/GATE7-REQUEST) — the deterministic mode must not hijack it.
	const text =
		"Search the web for a documentary about Indian railways and put the trailer on my timeline.";
	assert.equal(isWebMediaResearchRequest(text), false);
	assert.deepEqual(planCapabilities(text, null).profiles, [
		"editor_core",
		"web",
		"deep_browser",
		"media",
	]);
});
test("web-media-research: named provider escapes to the structured path", () => {
	for (const text of [
		"Search Pexels for skyline footage.",
		"Find skyline videos on Pixabay.",
		"Search the web for Pexels skyline clips.",
	]) {
		assert.equal(isWebMediaResearchRequest(text), false, text);
	}
});

test("web-media-research: pure info questions keep the fast path", () => {
	const text = "Search the web for the capital of France.";
	assert.equal(isWebMediaResearchRequest(text), false);
	const plan = planCapabilities(text, null);
	assert.ok(plan.profiles.includes("web"), "info search must keep web_search");
	assert.ok(!plan.profiles.includes("deep_browser"));
});

test("web-media-research: bare media ask without web intent stays agent-choice", () => {
	const text = "Find me skyline footage.";
	assert.equal(isWebMediaResearchRequest(text), false);
});

test("browser-first: system prompt encodes the visible-browser workflow", () => {
	for (const marker of [
		"BROWSER-FIRST RESEARCH",
		"persistent visible browser",
		"KEEP the search tab alive",
		"STOP and show candidates",
		"AUTH HARD-PAUSE",
		"same tab/session/URL",
		"mark that source unavailable",
		"Never loop Cloudflare",
		"BROWSER_HOST_RUNTIME_BROKEN",
		"browser_runtime_version",
		"after the user picks a candidate",
	]) {
		assert.ok(
			SYSTEM_PROMPT.includes(marker),
			`SYSTEM_PROMPT must contain: ${marker}`,
		);
	}
});

test("browser-first: takeover/resume tools encode the hard pause", () => {
	const tools = buildBrowserTools() as Record<string, any>;
	const takeControl = String(tools.browser_take_control?.description ?? "");
	const resume = String(tools.browser_resume?.description ?? "");
	const newTab = String(tools.browser_new_tab?.description ?? "");
	assert.ok(takeControl.includes("HARD-PAUSE"));
	assert.ok(takeControl.includes("do NOT navigate, refresh, retry"));
	assert.ok(resume.includes("still blocked"));
	assert.ok(newTab.includes("stay alive"));
});

test("browser-first: registry exposes the tools the plan gates", () => {
	const registry = buildEditorTools() as Record<string, unknown>;
	for (const name of [
		"browser_open",
		"browser_research_start",
		"browser_perceive",
		"browser_take_control",
		"browser_resume",
		"search_media",
		"web_search",
	]) {
		assert.ok(name in registry, `${name} must exist in the registry`);
	}
});

test("research-start: coordinator is the deterministic opening of research mode", async () => {
	const { TOOL_PROFILES } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	assert.ok(
		(TOOL_PROFILES.deep_browser as readonly string[]).includes(
			"browser_research_start",
		),
		"deep_browser must carry the coordinator or research mode has no deterministic opening",
	);
	// The production sentence enters research mode WITH the coordinator callable.
	const names = planActiveTools(
		"I need one skyline footage Go and search the web and show me the result",
		null,
	);
	assert.ok(
		names.includes("browser_research_start"),
		"research mode must offer browser_research_start",
	);
	for (const banned of ["search_media", "web_search"]) {
		assert.ok(!names.includes(banned), `${banned} must stay out of research mode`);
	}
});

test("research-mode: the multi-source stages are all callable", async () => {
	const { TOOL_PROFILES } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	for (const name of [
		"browser_research_start",
		"browser_research_expand",
		"browser_research_status",
		"browser_research_takeover",
	]) {
		assert.ok(
			(TOOL_PROFILES.deep_browser as readonly string[]).includes(name),
			`deep_browser must carry ${name}`,
		);
		const names = planActiveTools(
			"I need one skyline footage Go and search the web and show me the result",
			null,
		);
		assert.ok(names.includes(name), `research mode must offer ${name}`);
	}
});

test("research-mode: the source count is measured, never claimed", () => {
	const prompt = SYSTEM_PROMPT;
	// The honesty rules that make a research summary quotable: the count comes
	// from the runtime, domains are the unit, and thin coverage is reported as
	// thin rather than inflated to the target.
	for (const marker of [
		"MEASURED coverage",
		"distinct DOMAINS is the bar",
		"never claim a breadth you did not measure",
		"never infer a duration from a filename",
		"blocked permanently",
	]) {
		assert.ok(prompt.includes(marker), `SYSTEM_PROMPT must contain: ${marker}`);
	}
});

test("research-mode: expansion and takeover encode their stop conditions", () => {
	const tools = buildBrowserTools() as Record<string, any>;
	const expand = String(tools.browser_research_expand?.description ?? "");
	const takeover = String(tools.browser_research_takeover?.description ?? "");
	for (const marker of [
		"target_met",
		"no_leads_left",
		"tab_ceiling",
		"auth_required",
		"no_media",
		"stays open",
	]) {
		assert.ok(expand.includes(marker), `expand must encode: ${marker}`);
	}
	for (const marker of [
		"same tab",
		"no re-search",
		"browser_resume",
		"never retry it",
	]) {
		assert.ok(takeover.includes(marker), `takeover must encode: ${marker}`);
	}
});

test("research-start: coordinator description encodes the handoff contract", () => {
	const tools = buildBrowserTools() as Record<string, any>;
	const description = String(
		tools.browser_research_start?.description ?? "",
	);
	for (const marker of [
		"research tab",
		"auth_required",
		"no_search_box",
		"STOP",
		"ledger",
	]) {
		assert.ok(
			description.includes(marker),
			`coordinator description must contain: ${marker}`,
		);
	}
});
