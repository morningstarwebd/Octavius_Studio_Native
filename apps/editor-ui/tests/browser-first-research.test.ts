// Slice 6: browser-first web research acceptance.
//
// For: "I need one extra footage of a city skyline. Open the web and search it."
// the run must enter web-research mode: persistent visible browser ONLY.
// No Pexels API, no legacy web_search, no ephemeral browser-search helper.
// The agent stops at candidates and waits — never downloads unasked.
// Auth/Cloudflare is a hard pause on the same tab/session, never a retry loop.

import assert from "node:assert/strict";
import { test } from "node:test";
import { buildBrowserTools } from "../src/features/editor/ai/tools/browser-tools";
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

test("browser-first: browser_stop cancels natively instead of merely pausing", () => {
	const tools = buildBrowserTools() as Record<string, any>;
	const execute = String(tools.browser_stop?.execute ?? "");
	assert.ok(
		execute.includes("browserService.stop("),
		"browser_stop must invoke the out-of-band native cancel",
	);
	assert.ok(
		!execute.includes("browserService.pause("),
		"browser_stop must not be a pause wearing a stop name",
	);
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
		assert.ok(
			!names.includes(banned),
			`${banned} must stay out of research mode`,
		);
	}
});

test("research-mode: the multi-source stages are all callable", async () => {
	const { TOOL_PROFILES } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	for (const name of [
		"browser_research_start",
		"browser_research_expand",
		"browser_research_discover",
		"browser_research_status",
		"browser_research_takeover",
		"browser_research_resume",
		"browser_research_acquire",
		"browser_research_fulfill",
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
		"thin coverage",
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
		"not_found",
		"stays open",
	]) {
		assert.ok(expand.includes(marker), `expand must encode: ${marker}`);
	}
	for (const marker of [
		"same tab",
		"no re-search",
		"browser_research_resume",
		"wall_cleared",
		"never declare it cleared yourself",
		"explicitly confirm",
		"never poll",
	]) {
		assert.ok(takeover.includes(marker), `takeover must encode: ${marker}`);
	}
	// A research wall is recovered by verification, never by hand: the old
	// text taught browser_resume + a fresh perceive + self-declared clearance.
	assert.ok(
		!takeover.includes("browser_resume + a fresh"),
		"takeover must not teach the manual resume dance",
	);
});

test("research-discovery: the tool reaches the existing native command", async () => {
	// The integration boundary itself: the agent-facing tool must invoke the
	// native command that already works, with the payload it expects. Stubbing
	// the Tauri internals exercises the real tool -> client -> bridge path and
	// pins the exact command name and argument shape.
	const calls: { cmd: string; args: unknown }[] = [];
	const priorWindow = (globalThis as Record<string, unknown>).window;
	(globalThis as Record<string, unknown>).window = {
		__TAURI_INTERNALS__: {
			invoke: async (cmd: string, args: unknown) => {
				calls.push({ cmd, args });
				return {
					task_id: "research-1",
					query: "city skyline b roll",
					state: "ready",
					results: 6,
					new_domains: 4,
				};
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const output = await tools.browser_research_discover.execute({
		taskId: "research-1",
	});
	assert.equal(calls.length, 1, "exactly one native call");
	assert.equal(calls[0]?.cmd, "octavius_browser_research_discover");
	assert.deepEqual(
		calls[0]?.args,
		{ taskId: "research-1" },
		"taskId must reach native in the camelCase Tauri shape",
	);
	// The round's measured numbers must survive to the agent, unedited.
	const text = JSON.stringify(output);
	for (const marker of ["city skyline b roll", "new_domains", "4"]) {
		assert.ok(text.includes(marker), `agent must see: ${marker}`);
	}
	(globalThis as Record<string, unknown>).window = priorWindow;
});

test("research-discovery: an exhausted family is reported, not hidden", async () => {
	const priorWindow = (globalThis as Record<string, unknown>).window;
	(globalThis as Record<string, unknown>).window = {
		__TAURI_INTERNALS__: {
			invoke: async () => {
				throw "RESEARCH_DISCOVERY_EXHAUSTED: every related query for this task has already been asked";
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const output = await tools.browser_research_discover.execute({
		taskId: "research-1",
	});
	// A genuine end must reach the agent verbatim; swallowing it would let the
	// model report a truncated run as a finished one.
	assert.ok(
		JSON.stringify(output).includes("RESEARCH_DISCOVERY_EXHAUSTED"),
		"exhaustion must surface to the agent",
	);
	(globalThis as Record<string, unknown>).window = priorWindow;
});

test("research-discovery: the agent can act on next_discovery itself", async () => {
	// The live blocker this closes: native research knew the next query and the
	// agent had no tool to run it, so the loop could only be driven by hand.
	const tools = buildBrowserTools() as Record<string, any>;
	const discover = tools.browser_research_discover;
	assert.ok(discover, "browser_research_discover must exist");
	const description = String(discover.description ?? "");
	for (const marker of [
		"next_discovery",
		"SAME task_id",
		"You do not choose the query",
		"new_domains",
		"RESEARCH_DISCOVERY_EXHAUSTED",
		"discovery_exhausted",
		"browser_research_expand's stop field",
	]) {
		assert.ok(description.includes(marker), `discover must encode: ${marker}`);
	}
	// Only taskId is accepted: native derives the query, so a query parameter
	// would be a knob the coordinator ignores.
	const shape = Object.keys(discover.inputSchema?.jsonSchema?.properties ?? {});
	assert.deepEqual(shape, ["taskId"], "discover must take taskId alone");

	// It must be reachable in the deterministic research mode, not just present.
	const names = planActiveTools(
		"I need an extra city skyline footage. Open the web and search for it.",
		null,
	);
	assert.ok(
		names.includes("browser_research_discover"),
		"research mode must offer browser_research_discover",
	);
	const { TOOL_PROFILES } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	assert.ok(
		(TOOL_PROFILES.deep_browser as readonly string[]).includes(
			"browser_research_discover",
		),
		"deep_browser must carry browser_research_discover",
	);
});

test("research-discovery: an empty lead pool is never described as done", () => {
	const tools = buildBrowserTools() as Record<string, any>;
	const expand = String(tools.browser_research_expand?.description ?? "");
	// The old contract taught the opposite: it listed no_leads_left as a stop and
	// described target_met as "10 domains", so the agent ended runs at 5.
	assert.ok(
		expand.includes("NOT a stop: no_leads_left"),
		"expand must say an empty pool is not a stop",
	);
	assert.ok(
		expand.includes("browser_research_discover"),
		"expand must point at the discovery tool",
	);
	assert.ok(
		!expand.includes("target_met (10 distinct domains"),
		"expand must not redefine target_met as a domain count",
	);
	const prompt = SYSTEM_PROMPT;
	for (const marker of [
		"THAT IS NOT A STOP",
		"browser_research_discover(task_id)",
		"discovery_exhausted",
	]) {
		assert.ok(prompt.includes(marker), `SYSTEM_PROMPT must contain: ${marker}`);
	}
});

test("research-start: coordinator description encodes the handoff contract", () => {
	const tools = buildBrowserTools() as Record<string, any>;
	const description = String(tools.browser_research_start?.description ?? "");
	for (const marker of [
		"research tab",
		"auth_required",
		"no_search_box",
		"STOP",
		"ledger",
		"TOP-LEVEL",
		"RESEARCH_SESSION_HANDLE_UNAVAILABLE",
		"never perceive/act",
		"browser_research_expand",
	]) {
		assert.ok(
			description.includes(marker),
			`coordinator description must contain: ${marker}`,
		);
	}
});

test("research-resume: the verdict belongs to the report, never the agent", () => {
	// The NEXT 7 contract: resume must not trust the takeover action. The tool
	// takes no verdict argument — there is nothing for the agent to assert,
	// only a tab to re-check — and the description forbids self-declared
	// clearance.
	const tools = buildBrowserTools() as Record<string, any>;
	const resume = tools.browser_research_resume;
	assert.ok(resume, "browser_research_resume must exist");
	const description = String(resume.description ?? "");
	for (const marker of [
		"SAME task_id",
		"wall_cleared",
		"never decide it yourself",
		"RESEARCH_NO_WALL_TO_RESUME",
		"most recent unrecovered wall",
		"explicitly confirms",
		"never poll",
		"solved by the human, never by you",
	]) {
		assert.ok(description.includes(marker), `resume must encode: ${marker}`);
	}
	const shape = Object.keys(resume.inputSchema?.jsonSchema?.properties ?? {});
	assert.deepEqual(
		shape,
		["taskId", "tabId"],
		"resume takes the task and an optional tab — no verdict, no claim",
	);
});

test("research-resume: the tool reaches the existing native command", async () => {
	// Pins the exact command name and the Tauri argument shape, with and
	// without an explicit tab: an omitted tabId must arrive as null (native
	// resolves the task's most recent unrecovered wall), never as undefined.
	const calls: { cmd: string; args: unknown }[] = [];
	const priorWindow = (globalThis as Record<string, unknown>).window;
	(globalThis as Record<string, unknown>).window = {
		__TAURI_INTERNALS__: {
			invoke: async (cmd: string, args: unknown) => {
				calls.push({ cmd, args });
				return {
					task_id: "research-1",
					tab_id: "tab-3",
					wall_cleared: false,
					verified: true,
					evidence_title: "Just a moment...",
					evidence_url: "https://walled.example/",
				};
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const withoutTab = await tools.browser_research_resume.execute({
		taskId: "research-1",
	});
	const withTab = await tools.browser_research_resume.execute({
		taskId: "research-1",
		tabId: "tab-3",
	});
	assert.equal(calls.length, 2, "exactly one native call per execute");
	assert.equal(calls[0]?.cmd, "octavius_browser_research_resume");
	assert.deepEqual(
		calls[0]?.args,
		{ taskId: "research-1", tabId: null },
		"an omitted tab must arrive as null",
	);
	assert.deepEqual(calls[1]?.args, { taskId: "research-1", tabId: "tab-3" });
	// A still-present wall must reach the agent as a verdict, not an error to
	// work around: wall_cleared:false + verified:true means "leave it alone".
	for (const output of [withoutTab, withTab]) {
		const text = JSON.stringify(output);
		assert.ok(text.includes("wall_cleared"), "agent must see: wall_cleared");
		assert.ok(
			text.includes("Just a moment..."),
			"agent must see the evidence title",
		);
	}
	(globalThis as Record<string, unknown>).window = priorWindow;
});

test("research-resume: reachable in research mode, not just present", async () => {
	const names = planActiveTools(
		"I need an extra city skyline footage. Open the web and search for it.",
		null,
	);
	assert.ok(
		names.includes("browser_research_resume"),
		"research mode must offer browser_research_resume",
	);
	const { TOOL_PROFILES } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	assert.ok(
		(TOOL_PROFILES.deep_browser as readonly string[]).includes(
			"browser_research_resume",
		),
		"deep_browser must carry browser_research_resume",
	);
});

test("research-acquire: a thin pass-through, no acquisition logic in the tool", async () => {
	// The wrapper's whole job is to expose the native contract. Pins the
	// argument shape (evidence in, nothing invented) and the absence of any
	// verdict argument the agent could use to talk its way past a gate.
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const acquire = tools.browser_research_acquire;
	assert.ok(acquire, "browser_research_acquire must exist");
	const shape = acquire.inputSchema?.jsonSchema?.properties
		? Object.keys(acquire.inputSchema.jsonSchema.properties)
		: [];
	assert.deepEqual(
		shape.sort(),
		["directMediaUrl", "mediaKind", "requiresHuman", "sourceUrl", "taskId"],
		"the tool takes evidence only: no verdict, no credential, no policy",
	);
	for (const forbidden of [
		"verdict",
		"confirmed",
		"override",
		"force",
		"allowAuth",
		"license",
		"skipValidation",
	]) {
		assert.ok(
			!shape.includes(forbidden),
			`the acquire tool must not accept ${forbidden}`,
		);
	}
});

test("research-acquire: the description pins every terminal state", async () => {
	// The agent must be able to tell a failed ACQUISITION from a failed
	// RESEARCH run. If a state is unnamed here, the agent either retries it
	// or abandons the whole task over one unacquirable candidate.
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const description = String(tools.browser_research_acquire.description ?? "");
	for (const marker of [
		"imported",
		"requires_human",
		"unsupported",
		"acquisition_failed",
		"validation_failed",
		"reused_asset_id",
		"magic_signature",
		"A FAILED ACQUISITION IS NOT A FAILED RESEARCH RUN",
		"try the next one",
	]) {
		assert.ok(description.includes(marker), `description must state ${marker}`);
	}
	// And the two hard prohibitions the boundary exists for.
	assert.ok(
		description.includes("NEVER pass a page URL"),
		"must forbid treating a page URL as a media URL",
	);
	assert.ok(
		description.includes(
			"never retry an acquisition that returned requires_human",
		),
		"must forbid retrying a human-gated acquisition",
	);
});

test("research-acquire: exactly one native call, omitted evidence arrives as null", async () => {
	const calls: { cmd: string; args: any }[] = [];
	const priorWindow = (globalThis as Record<string, unknown>).window;
	(globalThis as Record<string, unknown>).window = {
		__TAURI_INTERNALS__: {
			invoke: async (cmd: string, args: unknown) => {
				calls.push({ cmd, args });
				return {
					task_id: "research-1",
					terminal: "unsupported",
					asset_id: null,
					reused_asset_id: null,
					failure: { unsupported: { reason: "no direct media URL" } },
					transitions: [
						{ state: "planned", at_ms: 1, note: "rank 1 score 51" },
						{ state: "unsupported", at_ms: 2, note: "no direct media URL" },
					],
					provenance: null,
				};
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const output = await tools.browser_research_acquire.execute({
		taskId: "research-1",
		sourceUrl: "https://stock.example/clip/1",
		mediaKind: "video",
	});
	assert.equal(calls.length, 1, "exactly one native call per execute");
	assert.equal(calls[0]?.cmd, "octavius_browser_research_acquire");
	assert.deepEqual(
		calls[0]?.args,
		{
			taskId: "research-1",
			sourceUrl: "https://stock.example/clip/1",
			directMediaUrl: null,
			mediaKind: "video",
			requiresHuman: false,
		},
		"omitted evidence arrives as null/false, never undefined",
	);
	// An honest unsupported must reach the agent as a readable terminal
	// state with its reason, not as a thrown failure to route around.
	const text = JSON.stringify(output);
	assert.ok(text.includes("unsupported"), "agent must see the terminal state");
	assert.ok(text.includes("no direct media URL"), "agent must see the reason");
	(globalThis as Record<string, unknown>).window = priorWindow;
});

test("research-acquire: reachable in research mode via deep_browser", async () => {
	const names = planActiveTools(
		"Find me 3 good city skyline clips and bring them into Octavius.",
		null,
	);
	assert.ok(
		names.includes("browser_research_acquire"),
		"research mode must offer browser_research_acquire",
	);
	const { TOOL_PROFILES } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	assert.ok(
		(TOOL_PROFILES.deep_browser as readonly string[]).includes(
			"browser_research_acquire",
		),
		"deep_browser must carry browser_research_acquire",
	);
});

test("research-fulfill: declares the asset goal through the native command", async () => {
	// The goal declaration is evidence in, verdict out: the tool takes a
	// task and a count, and returns the native fulfillment verdict — no
	// verdict of its own to assert.
	const calls: { cmd: string; args: any }[] = [];
	const priorWindow = (globalThis as Record<string, unknown>).window;
	(globalThis as Record<string, unknown>).window = {
		__TAURI_INTERNALS__: {
			invoke: async (cmd: string, args: unknown) => {
				calls.push({ cmd, args });
				return {
					requested: 3,
					imported: 1,
					state: "in_progress",
					next: "acquire_next",
					remaining_viable: 2,
					discovery_remaining: true,
					message:
						"1 of 3 imported; 2 viable candidates remain — acquire the next",
				};
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const fulfill = tools.browser_research_fulfill;
	assert.ok(fulfill, "browser_research_fulfill must exist");
	const output = await fulfill.execute({
		taskId: "research-1",
		requestedAssets: 3,
	});
	assert.equal(calls.length, 1, "exactly one native call per execute");
	assert.equal(calls[0]?.cmd, "octavius_browser_research_fulfill");
	assert.deepEqual(calls[0]?.args, {
		taskId: "research-1",
		requestedAssets: 3,
	});
	const text = JSON.stringify(output);
	assert.ok(text.includes("in_progress"), "agent must see the verdict state");
	assert.ok(text.includes("acquire_next"), "agent must see the next step");
	(globalThis as Record<string, unknown>).window = priorWindow;
});

test("research-fulfill: the acquire contract names every fulfillment direction", async () => {
	// The loop only works if the agent can read the verdict. If any
	// direction is unnamed, the agent either stops early or spins.
	const { buildBrowserTools } = await import(
		"../src/features/editor/ai/tools/browser-tools"
	);
	const tools = buildBrowserTools() as Record<string, any>;
	const description = String(tools.browser_research_acquire.description ?? "");
	for (const marker of [
		"browser_research_fulfill",
		"fulfilled",
		"acquire_next",
		"discover_more",
		"exhausted",
		"2 of 3 clips were acquired",
		"never stop early while fulfillment says work remains",
	]) {
		assert.ok(
			description.includes(marker),
			`acquire contract must state ${marker}`,
		);
	}
});

test("research-fulfill: reachable in research mode via deep_browser", async () => {
	const names = planActiveTools(
		"Find me 3 good city skyline clips and bring them into Octavius.",
		null,
	);
	assert.ok(
		names.includes("browser_research_fulfill"),
		"research mode must offer browser_research_fulfill",
	);
	const { TOOL_PROFILES } = await import(
		"../src/features/editor/ai/tools/capability-planner"
	);
	assert.ok(
		(TOOL_PROFILES.deep_browser as readonly string[]).includes(
			"browser_research_fulfill",
		),
		"deep_browser must carry browser_research_fulfill",
	);
});

test("research-recycling: the feed names the retired tab, not the mechanism", async () => {
	// A recycled tab changing sites with no explanation reads as the agent
	// wandering off. The milestone names the committed domain and the new one
	// in prose a person would say.
	const { recycledTabMessage, phraseFor } = await import(
		"../src/features/browser-agent/activity-feed"
	);
	assert.equal(
		recycledTabMessage("tab-4", "gettyimages.com", "pixabay.com"),
		"Reusing tab 4 (gettyimages.com inspection committed), now inspecting pixabay.com",
	);
	// Every research/workflow/stop tool must speak in prose: a raw tool name
	// in the feed would leak mechanism to the person watching.
	for (const [tool, phrase] of [
		["browser_research_start", "Searching the web"],
		["browser_research_expand", "Checking the next source"],
		["browser_research_status", "Reviewing research progress"],
		["browser_research_takeover", "Waiting for you to clear the block"],
		["browser_research_acquire", "Adding a selected clip"],
		["browser_research_fulfill", "Checking how many clips are ready"],
		["browser_research_discover", "Searching for more sources"],
		["browser_research_resume", "Checking whether the block is gone"],
		["browser_media_present", "Showing candidates"],
		["browser_media_acquire", "Adding selected clips"],
		["browser_media_place", "Adding to the timeline"],
		["browser_stop", "Stopping"],
	] as const) {
		assert.equal(phraseFor(tool), phrase);
	}
});
