import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
/**
 * agent-x-no-config-ui.test.ts — INVARIANT A + B (product contract).
 *
 * Locked product contract:
 *
 *   Agent X decides what tools/capabilities to use. The user expresses intent
 *   in natural language. When information is missing, Agent X asks for it
 *   naturally. The user never manages the agent's internal tool/capability
 *   configuration.
 *
 * These tests are SOURCE-level regression gates. They fail if anyone re-adds
 * a user-facing capability switch, a tool checkbox, or a probe button — the
 * exact class of UI the locked plan forbids.
 */
const SRC = join(process.cwd(), "src");

function walk(dir: string, out: string[] = []): string[] {
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) walk(full, out);
		else if (/\.(ts|tsx)$/.test(entry)) out.push(full);
	}
	return out;
}

const FILES = walk(SRC).map((p) => ({
	path: p,
	rel: p.slice(SRC.length + 1).replace(/\\/g, "/"),
	text: readFileSync(p, "utf8"),
}));

function read(rel: string): string {
	const hit = FILES.find((f) => f.rel === rel);
	assert.ok(hit, `missing expected source file: ${rel}`);
	return hit.text;
}

test("INVARIANT A1: AI store exposes no sendTools / setSendTools state", () => {
	const store = read("features/editor/ai/store/ai-store.ts");
	assert.doesNotMatch(
		store,
		/\bsendTools\b/,
		"production AI store must not carry a user-controlled tool toggle",
	);
	assert.doesNotMatch(store, /\bsetSendTools\b/);
});

test("INVARIANT A2: no user-facing send tools checkbox in settings UI", () => {
	const dialog = read("features/editor/ai/ui/ai-settings-dialog.tsx");
	assert.doesNotMatch(dialog, /\bsendTools\b/);
	assert.doesNotMatch(dialog, /Send editor tools to the model/);
});

test("INVARIANT A3: no capability/tool checkbox UI anywhere in the AI feature", () => {
	// Any checkbox whose label concerns tools/capabilities is forbidden product
	// surface. Unrelated controls (e.g. "Remember on this PC" credential
	// persistence) are legitimate and deliberately not matched.
	const CAPABILITY_LABEL =
		/(tool|capabilit|browser|timeline|effect|caption|keyframe|media|mask|audio|vision|export|render|profile)/i;
	const offenders: string[] = [];
	for (const f of FILES) {
		if (!f.rel.startsWith("features/editor/ai/ui/")) continue;
		// Inspect each checkbox together with the ~200 chars of label text
		// that follows it.
		const re = /type=["']checkbox["']/gi;
		let m: RegExpExecArray | null;
		while ((m = re.exec(f.text)) !== null) {
			const window = f.text.slice(m.index, m.index + 400);
			if (CAPABILITY_LABEL.test(window)) offenders.push(`${f.rel}:${m.index}`);
		}
	}
	assert.deepEqual(offenders, [], "capability/tool checkbox UI is forbidden");
});

test("INVARIANT A4: no L0-L3 probe button in the AI settings UI", () => {
	const dialog = read("features/editor/ai/ui/ai-settings-dialog.tsx");
	assert.doesNotMatch(
		dialog,
		/Run L0|L0→L3|L0->L3|check tool support/i,
		"capability probing must be automatic, never a button",
	);
});

test("INVARIANT A5: AI UI never renders internal profile/capability names", () => {
	// Profiles are an internal firewall concept (locked plan 03).
	const offenders: string[] = [];
	for (const f of FILES) {
		if (!f.rel.startsWith("features/editor/ai/ui/")) continue;
		if (/"deep_browser"|'deep_browser'|"editor_core"|'editor_core'/.test(f.text))
			offenders.push(f.rel);
	}
	assert.deepEqual(offenders, [], "internal profile names must not leak into UI");
});

test("INVARIANT B1: useAgentChat always builds the tool registry", () => {
	const hook = read("features/editor/ai/hooks/use-agent-chat.ts");
	assert.doesNotMatch(
		hook,
		/if \(!sendTools\)/,
		"the registry must never be conditionally emptied by a flag",
	);
	// The registry build itself must be unconditional inside the memo.
	assert.match(hook, /withAgentTaskEnvelope\(\s*buildEditorTools\(\)/);
});

test("INVARIANT B2: chat-only mode is reachable only from an empty registry or a non-tool-capable model", () => {
	const hook = read("features/editor/ai/hooks/use-agent-chat.ts");
	// Every chat-only assignment must be justified by `!attached` (misbuild) or
	// a model-capability/readiness verdict — never by user state.
	assert.match(hook, /if \(!attached\)/);
	assert.match(hook, /readiness\.toolSupport === false/);
	assert.match(hook, /!readiness\.ready/);
	assert.doesNotMatch(hook, /sendTools/);
});
