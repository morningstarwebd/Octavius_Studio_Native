import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
/**
 * web-search-contract.test.ts — GATE 8: browser-grounded web search.
 *
 * `web_search` is a high-level tool over the OWNED Chromium
 * (BrowserSearchService → BrowserUse Pi). No Tavily/Brave key, no search API.
 * Results are SearchCards (title/url/snippet/domain), never chat dumps.
 */
import { test } from "node:test";
import { buildEditorTools } from "../src/features/editor/ai/tools/registry";
import { buildWebSearchTools } from "../src/features/editor/ai/tools/web-search-tools";

test("GATE8: web_search tool exists and invokes the native search command", async () => {
	const tools = buildWebSearchTools() as unknown as Record<
		string,
		{ execute: (args: unknown, opts: unknown) => Promise<unknown> }
	>;
	assert.ok(tools.web_search, "web_search tool must exist");
});

test("GATE8: web_search is registered in the agent toolset", () => {
	const tools = buildEditorTools() as Record<string, unknown>;
	assert.ok("web_search" in tools, "registry must include web_search");
});

test("GATE8: interim deep_browser carrier retires once web_search exists", async () => {
	// GATE 6 installed a carrier rule (web intent → deep_browser) that
	// self-retires when web_search resolves. This pins the retirement:
	// with the tool present, pure-web plans must NOT grant deep_browser.
	const { planCapabilities } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	const plan = planCapabilities("Find the official Kolkata tourism website.", null);
	assert.ok(plan.profiles.includes("web"));
	assert.ok(
		!plan.profiles.includes("deep_browser"),
		"carrier must retire now that web_search exists",
	);
});

test("GATE8: web_search invokes the native octavius_web_search command", () => {
	const src = readFileSync(
		"src/features/editor/ai/tools/web-search-tools.ts",
		"utf8",
	);
	assert.ok(
		src.includes('"octavius_web_search"'),
		"web_search must invoke the native octavius_web_search command",
	);
});

test("GATE8: web_search off-shell reports unavailable (never fake results)", async () => {
	const tools = buildWebSearchTools() as unknown as Record<
		string,
		{ execute: (args: unknown, opts: unknown) => Promise<unknown> }
	>;
	const result = (await tools.web_search.execute(
		{ query: "example", count: 6 },
		{},
	)) as { ok: boolean; code?: string };
	assert.equal(result.ok, false);
	assert.equal(result.code, "AI_SEARCH_UNAVAILABLE");
});
