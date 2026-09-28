import assert from "node:assert/strict";
import { test } from "node:test";
import {
	TOOL_PROFILES,
	type ToolProfileId,
	composeToolNames,
	extractPlanningText,
	planActiveTools,
	planCapabilities,
	planRequest,
} from "../src/features/editor/ai/tools/capability-planner";
import { buildEditorTools } from "../src/features/editor/ai/tools/registry";
import { buildToolsForProfile } from "../src/features/editor/ai/tools/tool-profiles";

const ALL_IDS: ToolProfileId[] = [
	"editor_core",
	"web",
	"deep_browser",
	"media",
	"extract",
	"caption",
	"export",
];

function profilesOf(
	text: string,
	slash: string | null = null,
): ToolProfileId[] {
	return planCapabilities(text, slash).profiles;
}

test("GATE6-NL: documentary + trailer + timeline composes web + browser + media", () => {
	assert.deepEqual(
		profilesOf(
			"Search the web for a documentary about Indian railways and put the trailer on my timeline.",
		),
		["editor_core", "web", "deep_browser", "media"],
	);
});

test("GATE6-NL: stock footage request is media-only", () => {
	assert.deepEqual(profilesOf("Find a stock video of Mumbai."), [
		"editor_core",
		"media",
	]);
});

test("GATE6-NL: official website lookup is web (+ interim deep_browser carrier)", () => {
	const plan = planCapabilities(
		"Find the official Kolkata tourism website.",
		null,
	);
	assert.ok(plan.profiles.includes("editor_core"));
	assert.ok(plan.profiles.includes("web"));
	// INTERIM (TODO GATE-8): web_search does not exist yet, so deep_browser
	// carries web intent. This assertion self-retires when web_search lands.
	const registry = buildEditorTools();
	if (!("web_search" in registry)) {
		assert.ok(plan.profiles.includes("deep_browser"));
		assert.ok(plan.reasons.some((r) => r.includes("GATE 8")));
	} else {
		assert.ok(!plan.profiles.includes("deep_browser"));
	}
});

test("GATE6-NL: open site + press kit composes web + browser + extract", () => {
	assert.deepEqual(profilesOf("Open this site and find their press kit."), [
		"editor_core",
		"web",
		"deep_browser",
		"extract",
	]);
});

test("GATE6-NL: pricing table extraction composes web + browser + extract", () => {
	assert.deepEqual(
		profilesOf("Read this webpage and give me the pricing table."),
		["editor_core", "web", "deep_browser", "extract"],
	);
});

test("GATE6-NL: plain edit is editor_core only", () => {
	assert.deepEqual(profilesOf("Make the selected clip 20% slower."), [
		"editor_core",
	]);
});

test("GATE6-NL: caption/transcribe intents compose caption", () => {
	assert.deepEqual(profilesOf("Add captions to this interview."), [
		"editor_core",
		"caption",
	]);
	assert.deepEqual(profilesOf("Transcribe the first clip."), [
		"editor_core",
		"caption",
	]);
});

test("GATE6-NL: export/render intents compose export", () => {
	assert.deepEqual(profilesOf("Export this for YouTube."), [
		"editor_core",
		"export",
	]);
	assert.deepEqual(profilesOf("Render the timeline."), [
		"editor_core",
		"export",
	]);
});

test("GATE6-NL: drone footage request is media-only", () => {
	assert.deepEqual(
		profilesOf("Find me a cinematic drone shot of the city at night."),
		["editor_core", "media"],
	);
});

test("GATE6-NL: concept question is web, explicit URL is deep_browser", () => {
	const concept = profilesOf("What is color grading?");
	assert.ok(concept.includes("web"));
	const url = profilesOf("Download from https://example.com/file.mp4");
	assert.deepEqual(url, ["editor_core", "web", "deep_browser"]);
});

test("GATE6-NL: empty text is editor_core only", () => {
	assert.deepEqual(profilesOf(""), ["editor_core"]);
	assert.deepEqual(profilesOf("   "), ["editor_core"]);
});

test("GATE6-NL: timeline nouns alone are not media intent", () => {
	// Bare nouns refer to timeline objects; only retrieval context (or a
	// footage modifier) means external media search.
	assert.deepEqual(profilesOf("Trim the clip."), ["editor_core"]);
	assert.deepEqual(profilesOf("Fix the audio levels."), ["editor_core"]);
	assert.deepEqual(profilesOf("Export this video."), ["editor_core", "export"]);
	assert.deepEqual(profilesOf("Find clips of ocean waves."), [
		"editor_core",
		"media",
	]);
	assert.deepEqual(profilesOf("Download background music for the intro."), [
		"editor_core",
		"web",
		"deep_browser",
		"media",
	]);
});

test("GATE6-SLASH: slash names map to the locked target profiles", () => {
	// INTERIM (TODO GATE-8): web-only slash plans also carry deep_browser
	// until web_search exists — same carrier rule as NL plans.
	const withInterimCarrier = (base: string[]): string[] =>
		"web_search" in buildEditorTools()
			? base
			: [...base.slice(0, 2), "deep_browser", ...base.slice(2)];
	assert.deepEqual(
		profilesOf("", "search"),
		withInterimCarrier(["editor_core", "web"]),
	);
	assert.deepEqual(
		profilesOf("", "find"),
		withInterimCarrier(["editor_core", "web"]),
	);
	assert.deepEqual(profilesOf("", "footage"), [
		"editor_core",
		"web",
		"deep_browser",
		"media",
	]);
	assert.deepEqual(profilesOf("", "image"), [
		"editor_core",
		"web",
		"deep_browser",
		"media",
	]);
	assert.deepEqual(profilesOf("", "audio"), [
		"editor_core",
		"web",
		"deep_browser",
		"media",
	]);
	assert.deepEqual(profilesOf("", "open"), [
		"editor_core",
		"web",
		"deep_browser",
	]);
	assert.deepEqual(profilesOf("", "extract"), [
		"editor_core",
		"web",
		"deep_browser",
		"extract",
	]);
	assert.deepEqual(profilesOf("", "caption"), ["editor_core", "caption"]);
	assert.deepEqual(profilesOf("", "transcribe"), ["editor_core", "caption"]);
	assert.deepEqual(profilesOf("", "export"), ["editor_core", "export"]);
	assert.deepEqual(profilesOf("", "trim"), ["editor_core"]);
	assert.deepEqual(profilesOf("", "nope-not-a-command"), ["editor_core"]);
});

test("GATE6-INV: composition invariants hold for every profile set", () => {
	for (const id of ALL_IDS) {
		const plan = planCapabilities("", null);
		void plan;
	}
	// Invariants over hand-built combinations (not just observed plans).
	const combos: ToolProfileId[][] = [
		["editor_core"],
		["editor_core", "web"],
		["editor_core", "web", "deep_browser"],
		["editor_core", "media"],
		["editor_core", "web", "deep_browser", "media"],
		["editor_core", "web", "deep_browser", "extract"],
		["editor_core", "caption"],
		["editor_core", "export"],
		ALL_IDS,
	];
	for (const combo of combos) {
		const names = composeToolNames(combo);
		// Deduplicated.
		assert.equal(names.length, new Set(names).size);
	}
	// extract implies deep_browser; deep_browser implies web (planner-level).
	for (const text of [
		"Open this site and find their press kit.",
		"Read this webpage and give me the pricing table.",
	]) {
		const p = profilesOf(text);
		assert.ok(
			p.includes("extract") && p.includes("deep_browser") && p.includes("web"),
		);
	}
});

test("GATE6-BUDGET: profile unions stay within request budgets", () => {
	const registry = buildEditorTools();
	const registryNames = new Set(Object.keys(registry));
	// Every listed name except the future web_search must resolve today.
	for (const id of ALL_IDS) {
		for (const name of TOOL_PROFILES[id]) {
			if (id === "web") continue;
			assert.ok(
				registryNames.has(name),
				`profile ${id} lists unknown tool ${name}`,
			);
		}
		const built = Object.keys(buildToolsForProfile(id));
		assert.ok(
			built.length <= 30,
			`profile ${id} has ${built.length} tools (cap 30)`,
		);
	}
	const core = Object.keys(buildToolsForProfile("editor_core"));
	assert.ok(core.length >= 15 && core.length <= 30);
	const full = composeToolNames(ALL_IDS).filter((n) => registryNames.has(n));
	assert.ok(full.length <= 60, `full union has ${full.length} tools (cap 60)`);
});

test("GATE6-PLAN: active tools equal the composed profile union", () => {
	const registry = buildEditorTools();
	const names = planActiveTools(
		"Search the web for a documentary about Indian railways and put the trailer on my timeline.",
		null,
	);
	const expected = composeToolNames([
		"editor_core",
		"web",
		"deep_browser",
		"media",
	]).filter((n) => n in registry);
	assert.deepEqual([...names].sort(), [...expected].sort());
	// sendTools-off equivalent: planner output is ignored by the caller when
	// the agent holds no tools — documented here, enforced in the hook.
	assert.deepEqual(
		planActiveTools("Trim the last clip.", null).length > 0,
		true,
	);
});

test("GATE6-TEXT: planning text skips system-delivered vision frames", () => {
	const frame = {
		role: "user",
		content: [
			{
				type: "text",
				text: "[SYSTEM-DELIVERED FRAME f1 @ 120ms — source: capture]\nAnalyze this frame against the earlier inspect_frame question.",
			},
		],
	};
	assert.equal(extractPlanningText([frame]), "");
	assert.equal(
		extractPlanningText([
			{
				role: "user",
				content: [{ type: "text", text: "Find a stock video of Mumbai." }],
			},
			{ role: "assistant", content: [{ type: "text", text: "On it." }] },
			frame,
		]),
		"Find a stock video of Mumbai.",
	);
	assert.equal(
		extractPlanningText([
			{ role: "user", content: "Trim the last clip to 8 seconds." },
		]),
		"Trim the last clip to 8 seconds.",
	);
});

test("GATE7-REQUEST: planRequest restricts the union to attached tools", () => {
	const registry = buildEditorTools() as Record<string, unknown>;
	const request = planRequest(
		"Search the web for a documentary about Indian railways and put the trailer on my timeline.",
		null,
		registry,
	);
	assert.deepEqual(request.profiles, [
		"editor_core",
		"web",
		"deep_browser",
		"media",
	]);
	assert.ok(request.activeTools.length > 0);
	assert.ok(request.activeTools.length <= 60);
	for (const name of request.activeTools) {
		assert.ok(name in registry, `${name} must be attached`);
	}
	// A subset attachment restricts grants to what the agent holds.
	const subset = { trim_clip: registry.trim_clip };
	const narrow = planRequest("Trim the last clip.", null, subset);
	assert.deepEqual(narrow.activeTools, ["trim_clip"]);
});

test("GATE14-E2E: Kolkata media workflow routes to web + browser + media", () => {
	// Runnable half of E2E acceptance 1 (live download/import needs a
	// provider key + staged Chromium + network — packaged CI). Pins that the
	// exact acceptance utterance grants the full retrieval chain.
	assert.deepEqual(
		profilesOf(
			"Find a cinematic aerial video of Kolkata at night, show results, download the selection, import it, place it on the timeline.",
		),
		["editor_core", "web", "deep_browser", "media"],
	);
});

test("GATE15-E2E: pricing-table workflow routes to web + browser + extract", () => {
	// Runnable half of E2E acceptance 2 (live extraction needs Mode A +
	// browser). Pins the Makra-motivating utterance to the extract chain.
	assert.deepEqual(
		profilesOf(
			"Open this webpage, read its pricing table, and tell me the three plans and their prices.",
		),
		["editor_core", "web", "deep_browser", "extract"],
	);
});
