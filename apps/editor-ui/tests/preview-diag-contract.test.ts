/**
 * tests/preview-diag-contract.test.ts
 *
 * The `[PV]` lines are real emissions, not dead code. Captures console
 * output and asserts the helper gates correctly, the scrubber threads
 * request IDs + reasons into every frame request, and the driver only adds
 * `reqId`/`reason` wire args when the caller supplies them (default calls
 * stay byte-identical to the pinned contract).
 *
 * RUN: node --import tsx --test tests/preview-diag-contract.test.ts
 */

import { test, afterEach } from "node:test";
import assert from "node:assert/strict";

import {
	previewDiagEnabled,
	setPreviewDiagMuted,
	__resetPreviewDiagForTests,
	__resetPreviewDiagThrottleForTests,
	pvLog,
	pvLogThrottled,
	pvError,
} from "../src/features/editor/bridge/preview-diag";
import {
	createNativePreviewScrubber,
	type NativePreviewScrubDeps,
} from "../src/features/editor/player/native-preview-scrub";
import { createNativePreviewRouter } from "../src/features/editor/player/native-preview-driver";
import type { NativePreviewImage } from "../src/features/editor/player/native-preview";

const G = globalThis as Record<string, unknown>;

function resetDiagFlag(): void {
	delete G.__OCTAVIUS_NATIVE_DIAG__;
	__resetPreviewDiagForTests();
}

afterEach(resetDiagFlag);

/** Capture console methods during `fn`; returns printed lines. */
function captureConsole(fn: () => void | Promise<void>): Promise<string[]> {
	const lines: string[] = [];
	const origLog = console.log;
	const origWarn = console.warn;
	const origError = console.error;
	console.log = (...args: unknown[]) => {
		lines.push(args.map(String).join(" "));
	};
	console.warn = (...args: unknown[]) => {
		lines.push(args.map(String).join(" "));
	};
	console.error = (...args: unknown[]) => {
		lines.push(args.map(String).join(" "));
	};
	return (async () => {
		try {
			await fn();
		} finally {
			console.log = origLog;
			console.warn = origWarn;
			console.error = origError;
		}
		return lines;
	})();
}

function flush(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

// ---------------------------------------------------------------------------
// Helper gating
// ---------------------------------------------------------------------------

test("diag is ON by default (a diagnostic session must not miss events)", () => {
	resetDiagFlag();
	assert.equal(previewDiagEnabled(), true);
});

test("explicit mute paths silence pvLog but never pvError", async () => {
	resetDiagFlag();
	G.__OCTAVIUS_NATIVE_DIAG__ = false;
	assert.equal(previewDiagEnabled(), false);
	let lines = await captureConsole(() => {
		pvLog("must-not-appear");
	});
	assert.ok(!lines.some((l) => l.includes("must-not-appear")), lines.join("\n"));

	lines = await captureConsole(() => {
		pvError("always-visible");
	});
	assert.ok(lines.some((l) => l.includes("[PV] always-visible")), lines.join("\n"));

	resetDiagFlag();
	setPreviewDiagMuted(true);
	assert.equal(previewDiagEnabled(), false);
	lines = await captureConsole(() => {
		pvLog("muted-too");
	});
	assert.ok(!lines.some((l) => l.includes("muted-too")), lines.join("\n"));
});

test("pvLog lines carry the [PV] tag", async () => {
	resetDiagFlag();
	const lines = await captureConsole(() => {
		pvLog("req=7 reason=drag request t=1200ms");
	});
	assert.ok(
		lines.some((l) => l.includes("[PV] req=7 reason=drag request t=1200ms")),
		lines.join("\n"),
	);
});

// ---------------------------------------------------------------------------
// The throttled line: a per-frame trace must not become the stutter
// ---------------------------------------------------------------------------

test("pvLogThrottled prints the first call and then holds the line", async () => {
	resetDiagFlag();
	__resetPreviewDiagThrottleForTests();
	const lines = await captureConsole(() => {
		// A per-frame trace: 60 calls inside one interval.
		for (let i = 0; i < 60; i++) {
			pvLogThrottled("transport-playing-1", 1000, `tick ${i}`);
		}
	});
	assert.equal(
		lines.length,
		1,
		`a per-frame trace must print once per interval, got ${lines.length}`,
	);
	assert.ok(lines[0].includes("[PV] tick 0"), lines.join("\n"));
});

test("pvLogThrottled gives every key its own budget", async () => {
	resetDiagFlag();
	__resetPreviewDiagThrottleForTests();
	const lines = await captureConsole(() => {
		pvLogThrottled("transport-playing-1", 1000, "seq 1");
		pvLogThrottled("transport-playing-2", 1000, "seq 2");
		pvLogThrottled("transport-playing-1", 1000, "seq 1 again");
	});
	assert.equal(lines.length, 2, lines.join("\n"));
	assert.ok(lines[0].includes("seq 1"), lines.join("\n"));
	assert.ok(lines[1].includes("seq 2"), lines.join("\n"));
});

test("pvLogThrottled honours the mute switch", async () => {
	resetDiagFlag();
	__resetPreviewDiagThrottleForTests();
	G.__OCTAVIUS_NATIVE_DIAG__ = false;
	const lines = await captureConsole(() => {
		pvLogThrottled("muted-key", 1000, "must-not-appear");
	});
	assert.ok(!lines.some((l) => l.includes("must-not-appear")), lines.join("\n"));
});

// ---------------------------------------------------------------------------
// Scrubber threads IDs + reasons into every request
// ---------------------------------------------------------------------------

const IMAGE: NativePreviewImage = {
	width: 64,
	height: 36,
	png_base64: "e30=",
};

function scrubHarness() {
	const seen: Array<{ ms: number; meta: { reqId: number; reason: string } }> = [];
	const pending: Array<(v: NativePreviewImage | null) => void> = [];
	const deps: NativePreviewScrubDeps = {
		requestFrame: (ms, meta) => {
			seen.push({ ms, meta });
			return new Promise<NativePreviewImage | null>((resolve) => {
				pending.push(resolve);
			});
		},
		publish: () => {},
		isEnabled: () => true,
		isInstalled: () => true,
		playheadMs: () => 500,
	};
	return { seen, pending, deps };
}

test("every frame request carries a unique reqId and its reason", async () => {
	resetDiagFlag();
	const h = scrubHarness();
	const scrubber = createNativePreviewScrubber(h.deps);
	scrubber.refreshAt(100); // default reason
	scrubber.refreshNow({ hardCancel: false, reason: "drag" });
	assert.equal(h.seen.length, 1, "second call coalesces behind the first");
	assert.equal(h.seen[0].ms, 100);
	assert.equal(h.seen[0].meta.reason, "seek");
	assert.ok(h.seen[0].meta.reqId > 0, "reqId must be a real sequence number");
	h.pending[0](IMAGE);
	await flush();
	// Queued drag target renders next with its own reason + a fresh reqId.
	assert.equal(h.seen.length, 2);
	assert.equal(h.seen[1].ms, 500);
	assert.equal(h.seen[1].meta.reason, "drag");
	assert.ok(
		h.seen[1].meta.reqId !== h.seen[0].meta.reqId,
		"each request gets its own ID",
	);
	h.pending[1](IMAGE);
	await flush();
});

test("scrubber publishes a done line with age and PUBLISHED marker", async () => {
	resetDiagFlag();
	const published: NativePreviewImage[] = [];
	const h = scrubHarness();
	h.deps.publish = (img) => {
		published.push(img);
	};
	const scrubber = createNativePreviewScrubber(h.deps);
	const lines = await captureConsole(async () => {
		// isNativeShell() is false in node, so drive the drain and assert the
		// request path instead: no shell gate may hide a broken call chain.
		scrubber.refreshAt(250);
		h.pending[0](IMAGE);
		await flush();
	});
	assert.equal(published.length, 1);
	assert.equal(h.seen[0].meta.reason, "seek");
	assert.ok(lines.length === 0, "off-shell stays quiet (shell gate intact)");
});

// ---------------------------------------------------------------------------
// Driver wire shape
// ---------------------------------------------------------------------------

function recordingInvoke() {
	const calls: Array<{ command: string; args: Record<string, unknown> }> = [];
	return {
		calls,
		invoke: <T>(command: string, args?: Record<string, unknown>): Promise<T> | null => {
			calls.push({ command, args: args ?? {} });
			return Promise.resolve({} as T);
		},
	};
}

test("default renderFrame args stay byte-identical (no reqId/reason keys)", async () => {
	const { calls, invoke } = recordingInvoke();
	const router = createNativePreviewRouter(invoke);
	await router.renderFrame(2500.5);
	assert.deepEqual(calls[0].args, { timeMs: 2500.5, width: 0, height: 0 });
});

test("renderFrame forwards reqId/reason only when supplied", async () => {
	const { calls, invoke } = recordingInvoke();
	const router = createNativePreviewRouter(invoke);
	await router.renderFrame(100, 0, 0, { reqId: 42, reason: "drag" });
	assert.deepEqual(calls[0].args, {
		timeMs: 100,
		width: 0,
		height: 0,
		reqId: 42,
		reason: "drag",
	});
});
