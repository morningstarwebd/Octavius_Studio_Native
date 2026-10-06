import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
	buildResearchTools,
	consumeExtractionBudget,
} from "../src/features/editor/ai/tools/research-tools";

const tool = readFileSync(
	"src/features/editor/ai/tools/research-tools.ts",
	"utf8",
);
const extractionCommand = "octavius_research_extract";

test("research extraction is schema-bound and separate from browser control", () => {
	assert.match(tool, new RegExp(extractionCommand));
	assert.match(tool, /untrusted-web-content/);
	// The native pipeline is DOM-only: it parses, it never acts. This is
	// asserted against the Rust source so a future change cannot quietly give
	// extraction a navigation or input capability.
	//
	// Comments are stripped, and the Rust test module is excluded, before the
	// scan. `research.rs` now has its own tests that assert this same rule, and
	// they necessarily *name* the forbidden strings in their list and in the doc
	// comment explaining why the tab reload was removed. Scanning raw text finds
	// those and fails forever — the same trap as a "no screenshots here" check
	// that trips over the comment saying there are none.
	const rust = readFileSync(
		"../../apps/desktop/src-tauri/src/research.rs",
		"utf8",
	)
		.split("mod tests")[0]
		.replace(/\/\/.*$/gm, "");
	assert.doesNotMatch(
		rust,
		/Input\.dispatch|Page\.navigate|\.click\(|document\.querySelector/,
	);
	assert.match(
		readFileSync("../../apps/desktop/src-tauri/src/research.rs", "utf8"),
		/EXTRACTION_SCHEMA_TOO_LARGE/,
	);
	assert.match(rust, /https:/);
});

test("extraction is local: no cloud endpoint, no API key, no LLM call", () => {
	const rust = readFileSync(
		"../../apps/desktop/src-tauri/src/research.rs",
		"utf8",
	);
	// The retired hosted service and the gateway-LLM extraction pass are gone.
	assert.doesNotMatch(rust, /makralabs|MAKRA_API_KEY|api_key/i);
	assert.doesNotMatch(rust, /octavius_ai_generate|extract_local/);
	// Exactly one extraction method remains, and it is local.
	assert.match(rust, /BrowserDom/);
	assert.doesNotMatch(rust, /MakraHosted|MakraLocal/);
});

test("GATE9: extraction budget caps L3 calls per agent run", () => {
	const runA = "run-budget-a";
	const runB = "run-budget-b";
	for (let i = 0; i < 5; i++) {
		const slot = consumeExtractionBudget(runA);
		assert.equal(slot.allowed, true, `call ${i + 1} of run A must be allowed`);
		assert.equal(slot.remaining, 4 - i);
	}
	const denied = consumeExtractionBudget(runA);
	assert.equal(denied.allowed, false);
	assert.equal(denied.remaining, 0);
	// A new run gets a fresh budget.
	const fresh = consumeExtractionBudget(runB);
	assert.equal(fresh.allowed, true);
	assert.equal(fresh.remaining, 4);
});

test("GATE9: exhausted budget fails before any native call", async () => {
	const tools = buildResearchTools() as unknown as Record<
		string,
		{ execute: (args: unknown, opts: unknown) => Promise<unknown> }
	>;
	// No agent run is open in tests, so execute() budgets against the null
	// run: exhaust it, then assert the tool refuses before touching IPC.
	for (let i = 0; i < 5; i++) consumeExtractionBudget(null);
	const result = (await tools.research_extract.execute(
		{ url: "https://example.com/", fields: ["title"] },
		{},
	)) as { ok: boolean; code?: string };
	assert.equal(result.ok, false);
	assert.equal(result.code, "EXTRACTION_BUDGET_EXCEEDED");
});

test("GATE9: tool describes progressive use and budget", () => {
	assert.match(tool, /MAX_EXTRACTIONS_PER_RUN/);
	assert.match(tool, /EXTRACTION_BUDGET_EXCEEDED/);
	assert.match(tool, /L3|progressive/i);
});

test("GATE9: browser exposes a read-only structural source op", () => {
	// The op moved off the retired Node worker onto the Rust embedded
	// transport (Phase 22); it is still a bounded, read-only source read.
	const transport = readFileSync(
		"../../apps/desktop/src-tauri/src/browser/runtime.rs",
		"utf8",
	);
	assert.match(transport, /page\.source/);
});
