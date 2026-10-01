import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-auto-probe.test.ts — INVARIANT C + D (locked plan 02.2).
 *
 * Capability probing must be AUTOMATIC and SILENT:
 *   unknown provider/model → probe once → cache → normal execution
 *   known capability       → cache hit, never probe again
 *   tool-incapable model   → clear natural-language explanation, no UI
 *
 * There is no probe button and no diagnostic screen; `ensureAgentPathProbed`
 * is the only entry point the runtime uses.
 */
import {
	clearToolSupportCache,
	getToolSupport,
} from "../src/features/editor/ai/runtime/model-capabilities";
import { noToolsNotice } from "../src/features/editor/ai/tools/capability-planner";
import type { AIConnectionConfig } from "../src/features/editor/ai/types";

const CFG: AIConnectionConfig = {
	id: "openrouter",
	label: "OpenRouter",
	baseUrl: "https://openrouter.ai/api/v1",
	model: "vendor/tool-capable",
};

/**
 * Contract-level test of `ensureAgentPathProbed`. The probe transport is
 * injected so the test drives the REAL exported function (including its
 * caching and stream-before-tool ordering) without a live gateway.
 */
async function ensureWith(
	cfg: AIConnectionConfig,
	probe: () => Promise<{
		ok: boolean;
		error?: string;
		detail?: string;
		steps?: { stream?: boolean; tool_call?: boolean };
	}>,
): Promise<boolean> {
	const mod = await import("../src/features/editor/ai/provider-registry");
	// Contract is fixed; this asserts it at runtime rather than by regex.
	const fn = (mod as unknown as {
		ensureAgentPathProbed?: (
			c: AIConnectionConfig,
			deps?: { probe?: typeof probe },
		) => Promise<boolean>;
	}).ensureAgentPathProbed;
	assert.equal(typeof fn, "function", "ensureAgentPathProbed must be exported");
	return (fn as NonNullable<typeof fn>)(cfg, { probe });
}

test("INVARIANT D1: unknown model is probed once and the verdict is cached", async () => {
	clearToolSupportCache();
	assert.equal(getToolSupport(CFG.id, CFG.model), null, "starts unknown");

	let calls = 0;
	const probe = async () => {
		calls += 1;
		// The real probeAgentPath writes setToolSupport itself once the
		// stream step passes; mirror that so the cache is observable.
		clearToolSupportCache();
		const { setToolSupport } = await import(
			"../src/features/editor/ai/runtime/model-capabilities"
		);
		return { ok: true, steps: { stream: true, tool_call: true } } as const;
	};

	const first = await ensureWith(CFG, async () => {
		calls += 1;
		const { setToolSupport } = await import(
			"../src/features/editor/ai/runtime/model-capabilities"
		);
		setToolSupport(CFG.id, CFG.model, true);
		return { ok: true, steps: { stream: true, tool_call: true } };
	});
	assert.equal(first, true, "tool-capable model proceeds");
	assert.equal(calls, 1, "probe ran exactly once");
	assert.equal(getToolSupport(CFG.id, CFG.model), true, "verdict cached");

	// Second request must be a pure cache hit — no second probe.
	const second = await ensureWith(CFG, async () => {
		calls += 1;
		return { ok: true, steps: { stream: true, tool_call: true } };
	});
	assert.equal(second, true);
	assert.equal(calls, 1, "cache hit must not re-probe");
	clearToolSupportCache();
});

test("INVARIANT D2: a stream failure throws and never poisons the tool cache", async () => {
	clearToolSupportCache();
	await assert.rejects(
		ensureWith(CFG, async () => ({
			ok: false,
			error: "stream died",
			steps: { stream: false, tool_call: false },
		})),
		/stream died/,
	);
	assert.equal(
		getToolSupport(CFG.id, CFG.model),
		null,
		"a transport failure says nothing about tool support",
	);
	clearToolSupportCache();
});

test("INVARIANT D3: tool-incapable model resolves to false (not an error)", async () => {
	clearToolSupportCache();
	const supported = await ensureWith(CFG, async () => {
		const { setToolSupport } = await import(
			"../src/features/editor/ai/runtime/model-capabilities"
		);
		setToolSupport(CFG.id, CFG.model, false);
		return { ok: false, steps: { stream: true, tool_call: false } };
	});
	assert.equal(supported, false);
	assert.equal(getToolSupport(CFG.id, CFG.model), false);
	clearToolSupportCache();
});

test("INVARIANT C: a tool-less model yields a clear NL explanation, not a screen", () => {
	const notice = noToolsNotice(true, CFG.model);
	assert.match(notice, /cannot perform it with the current model/);
	assert.match(notice, /tool-capable model/);
	// It must forbid claiming work it cannot do.
	assert.match(notice, /NEVER claim an action was performed/);
	// And it must not expose internal plumbing vocabulary.
	assert.doesNotMatch(notice, /deep_browser|editor_core|profile|activeTools/);
});
