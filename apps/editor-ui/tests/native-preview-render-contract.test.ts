/**
 * tests/native-preview-render-contract.test.ts
 *
 * Contract tests for the unified preview-render pipeline UI surface
 * (stage 7 of the pipeline plan, docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_RENDER_PIPELINE_PLAN.md).
 *
 * WHAT THESE PROVE
 * ----------------
 *   - every client leg issues the exact gate-visible `octavius_preview_render_*`
 *     literal, through THE injectable invoke (no hidden commands);
 *   - off-shell (invoke → null) every leg resolves null and issues nothing;
 *   - rejections PROPAGATE — never a swallowed "success";
 *   - the status event name, the window-event funnel constants, and the
 *     queue → generate behavior are pinned;
 *   - the bar's color contract: the GREEN BAR is emerald, terminal errors
 *     are red, stale is sky, pending is amber, missing is a white ghost;
 *   - the wiring surfaces stay gate-visible: the subscribe + first pull +
 *     window-event funnel in the hook, the timeline mount, the Enter
 *     shortcut guard shape, the Sequence menu items;
 *   - the 6 allowlist entries exist with a contractTest + wiredOn.
 *
 * RUN: node --import tsx --test tests/native-preview-render-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	createNativePreviewRenderClient,
	defaultNativePreviewRenderClient,
	NATIVE_PREVIEW_RENDER_STATUS_EVENT,
	type NativePreviewRenderStatus,
} from "../src/features/editor/bridge/native-preview-render-client";
import {
	PREVIEW_RENDER_IN_TO_OUT_EVENT,
	PREVIEW_RENDER_CANCEL_EVENT,
} from "../src/features/editor/hooks/use-preview-render-status";

const HERE = dirname(fileURLToPath(import.meta.url));
const EDITOR_SRC = join(HERE, "..", "src", "features", "editor");
const REPO_ROOT = join(HERE, "..", "..", "..");

const readSrc = (...parts: string[]) => readFileSync(join(EDITOR_SRC, ...parts), "utf8");

/** Command-faking invoke: records every call, resolves per script. */
function fakeInvoke(resolveWith: unknown = null) {
	const calls: Array<{ command: string; args: Record<string, unknown> | undefined }> = [];
	const invoke = <T,>(
		command: string,
		args?: Record<string, unknown>,
	): Promise<T> | null => {
		calls.push({ command, args });
		return resolveWith === null
			? null
			: Promise.resolve(resolveWith as T);
	};
	return { invoke: invoke as Parameters<typeof createNativePreviewRenderClient>[0], calls };
}

// ---------------------------------------------------------------- commands

test("every leg issues the exact gate-visible command literal", async () => {
	const fake = fakeInvoke();
	const client = createNativePreviewRenderClient(fake.invoke);
	await client.setEnabled(true);
	await client.cancel("job-7");
	await client.cancel();
	await client.status();
	await client.clear();
	assert.deepEqual(
		fake.calls.map((c) => c.command),
		[
			"octavius_preview_render_set_enabled",
			"octavius_preview_render_cancel",
			"octavius_preview_render_cancel",
			"octavius_preview_render_status",
			"octavius_preview_render_clear",
		],
	);
});

test("generate carries fromMs/toMs/tier scalars; marks absent omit them", async () => {
	const fake = fakeInvoke("job-1");
	const client = createNativePreviewRenderClient(fake.invoke);
	await client.generate(1200, 4800, "half");
	await client.generate();
	assert.equal(fake.calls[0].command, "octavius_preview_render_generate");
	assert.equal(fake.calls[0].args?.fromMs, 1200);
	assert.equal(fake.calls[0].args?.toMs, 4800);
	assert.equal(fake.calls[0].args?.tier, "half");
	assert.equal(fake.calls[1].args?.fromMs, undefined);
	assert.equal(fake.calls[1].args?.toMs, undefined);
});

test("off-shell (invoke -> null) every leg resolves null and issues nothing else", async () => {
	const fake = fakeInvoke(null);
	const client = createNativePreviewRenderClient(fake.invoke);
	assert.equal(await client.setEnabled(true), null);
	assert.equal(await client.generate(0, 100, "quarter"), null);
	assert.equal(await client.status(), null);
});

test("rejections propagate — a failed leg is surfaced, never faked", async () => {
	const rejecting = createNativePreviewRenderClient(
		((_command: string, _args?: Record<string, unknown>): Promise<never> | null =>
			Promise.reject(new Error("preview_render_not_ready"))) as Parameters<
			typeof createNativePreviewRenderClient
		>[0],
	);
	await assert.rejects(() => rejecting.status(), /preview_render_not_ready/);
	const offShellClear = createNativePreviewRenderClient(
		((_command: string): null => null) as unknown as Parameters<
			typeof createNativePreviewRenderClient
		>[0],
	);
	assert.equal(await offShellClear.clear(), null);
});

test("the default client binds the zero-dependency shim invoke", () => {
	assert.equal(typeof defaultNativePreviewRenderClient().generate, "function");
});

// ------------------------------------------------------------------- event

test("the status event + window-event funnel constants are pinned", () => {
	assert.equal(NATIVE_PREVIEW_RENDER_STATUS_EVENT, "octavius://preview-render-status");
	assert.equal(PREVIEW_RENDER_IN_TO_OUT_EVENT, "preview-render-in-to-out");
	assert.equal(PREVIEW_RENDER_CANCEL_EVENT, "preview-render-cancel");
});

// ------------------------------------------------------------------- colors

test("bar color contract: green bar is emerald; errors red; stale sky; pending amber; missing ghost", () => {
	const barSrc = readSrc("timeline", "preview-render-bar.tsx");
	assert.ok(barSrc.includes('ready: "#10b981"'), "ready must be emerald-500");
	assert.ok(barSrc.includes('rendering: "#f59e0b"'), "rendering must be amber-500");
	assert.ok(barSrc.includes('stale: "#0ea5e9"'), "stale must be sky-500");
	assert.ok(barSrc.includes('failed: "#ef4444"'), "failed must be red-500");
	assert.ok(barSrc.includes('cancelled: "#ef4444"'), "cancelled must be red-500");
	assert.ok(
		barSrc.includes('missing: "rgba(255, 255, 255, 0.05)"'),
		"missing is the white ghost",
	);
});

test("timeline bar has no standalone render button and keeps timeline clean", () => {
	const barSrc = readSrc("timeline", "preview-render-bar.tsx");
	assert.ok(
		!barSrc.includes("renders\n\t\t\t</button>"),
		"must not contain standalone renders button on timeline bar",
	);
	assert.ok(
		!barSrc.includes("Render In-to-Out\n\t\t\t\t\t\t</button>"),
		"must not contain duplicate Render In-to-Out button in popover",
	);
});

test("timeline bar thickness and precision geometry contract", () => {
	const barSrc = readSrc("timeline", "preview-render-bar.tsx");
	assert.ok(
		barSrc.includes("const BAR_HEIGHT = 3;"),
		"bar height must be restrained 3px",
	);
	assert.ok(
		barSrc.includes("const ROW_HEIGHT = 3;"),
		"row height must match 3px to eliminate empty vertical space",
	);
	assert.ok(
		barSrc.includes("Math.round(Math.max(x0, 0))"),
		"x0 boundary must be integer rounded to avoid anti-aliasing fuzz",
	);
	assert.ok(
		barSrc.includes("Math.round(Math.min(x1, width))"),
		"x1 boundary must be integer rounded to match adjacent chunk edge",
	);
});

// ------------------------------------------------------------------ wiring

test("hook subscribes the status stream, pulls once, and funnels the window event", () => {
	const hookSrc = readSrc("hooks", "use-preview-render-status.ts");
	assert.ok(
		hookSrc.includes("listenNativeEvent"),
		"hook must subscribe via listenNativeEvent",
	);
	assert.ok(
		hookSrc.includes("NATIVE_PREVIEW_RENDER_STATUS_EVENT"),
		"hook subscribes the coalesced status stream",
	);
	assert.ok(
		hookSrc.includes("client.status()"),
		"hook does one first-pull so first paint shows truth",
	);
	assert.ok(
		hookSrc.includes(`window.addEventListener(PREVIEW_RENDER_IN_TO_OUT_EVENT`),
		"hook consumes the in-to-out funnel event",
	);
	assert.ok(
		hookSrc.includes(`window.addEventListener(PREVIEW_RENDER_CANCEL_EVENT`),
		"hook consumes the cancel funnel event",
	);
	// A tier select must never be a render trigger (design invariant).
	assert.ok(
		!hookSrc.includes("setTier"),
		"tier select is component state traveling with the next generate call",
	);
});

test("timeline mounts the bar after the ruler and guards the Enter shortcut", () => {
	const timelineSrc = readSrc("timeline", "timeline.tsx");
	assert.ok(
		timelineSrc.includes("<PreviewRenderBar"),
		"the green bar must be mounted in the timeline",
	);
	assert.ok(
		timelineSrc.includes('e.key !== "Enter" || e.repeat'),
		"Enter shortcut must not fire on repeats",
	);
	assert.ok(
		timelineSrc.includes("tag === \"input\" || tag === \"textarea\""),
		"Enter shortcut must skip text-editable focus targets",
	);
	assert.ok(
		timelineSrc.includes("PREVIEW_RENDER_IN_TO_OUT_EVENT"),
		"Enter dispatches the same funnel the menu uses",
	);
	assert.ok(
		timelineSrc.includes("hasMarks"),
		"Enter shortcut handles both mark range and full sequence fallback",
	);
});

test("hook sequences setEnabled before generate to avoid initialization race", () => {
	const hookSrc = readSrc("hooks", "use-preview-render-status.ts");
	const setEnabledIndex = hookSrc.indexOf(".setEnabled(true)");
	const generateIndex = hookSrc.indexOf(".generate(");
	assert.ok(setEnabledIndex !== -1, "hook must enable cache");
	assert.ok(generateIndex !== -1, "hook must invoke generate");
	assert.ok(
		setEnabledIndex < generateIndex,
		"setEnabled(true) must be sequenced before generate()",
	);
});

test("timeline context menu carries Render Previews In-to-Out", () => {
	const clipMenuSrc = readSrc("timeline", "clip-context-menu.tsx");
	assert.ok(
		clipMenuSrc.includes('label: "Render Previews In-to-Out"'),
		"Clip context menu must expose Render Previews In-to-Out",
	);
	const managerSrc = readSrc("timeline", "timeline-context-menu-manager.tsx");
	assert.ok(
		managerSrc.includes("PREVIEW_RENDER_IN_TO_OUT_EVENT"),
		"Context menu manager dispatches PREVIEW_RENDER_IN_TO_OUT_EVENT",
	);
});

test("menu bar Sequence menu carries the render/cancel items", () => {
	const menuSrc = readSrc("menu-bar.tsx");
	assert.ok(
		menuSrc.includes('label: "Render Previews In-to-Out"'),
		"Sequence menu must expose Render In-to-Out",
	);
	assert.ok(
		menuSrc.includes('label: "Cancel Preview Render"'),
		"Sequence menu must expose Cancel",
	);
	assert.ok(
		menuSrc.includes('new CustomEvent("preview-render-in-to-out")'),
		"menu items funnel through the pinned window event",
	);
});

// ---------------------------------------------------------------- allowlist

test("all six bridge surfaces are allowlisted with ledger + contract wiring", () => {
	// TS: the allowlist entries are objects with reason/ledger/contractTest/wiredOn.
	const allowlist = JSON.parse(
		readFileSync(join(REPO_ROOT, "verify", "bridge-wiring-allowlist.json"), "utf8"),
	) as {
		wired?: Record<
			string,
			{ reason: string; ledger: string; contractTest: string; wiredOn: string }
		>;
	};
	for (const key of [
		"octavius_preview_render_set_enabled",
		"octavius_preview_render_generate",
		"octavius_preview_render_cancel",
		"octavius_preview_render_status",
		"octavius_preview_render_clear",
		"octavius://preview-render-status",
	]) {
		const entry = allowlist.wired?.[key];
		assert.ok(entry, `allowlist entry missing: ${key}`);
		assert.ok(
			entry.reason?.length > 20 && entry.ledger && entry.contractTest && entry.wiredOn,
			`allowlist entry incomplete for ${key}`,
		);
		assert.equal(entry.contractTest, "apps/editor-ui/tests/native-preview-render-contract.test.ts");
	}
});
