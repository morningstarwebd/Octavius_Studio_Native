/**
 * tests/perf-mode.test.ts
 *
 * THE DEVELOPMENT PERFORMANCE MODE
 * -------------------------------
 * In the dev build every `console.log` is intercepted by the Next.js dev
 * overlay and forwarded to the dev server - ON THE SAME WebView2 UI THREAD
 * that has to acknowledge the native shared-buffer presentation post. A
 * saturated UI thread makes that acknowledgement miss its 100 ms deadline,
 * and the failure chain that follows degrades presentation for good.
 *
 * So the dev build can poison the very measurement it is trying to take.
 * The performance mode turns the flood off so playback can be measured.
 *
 * THE CONTRACT THIS FILE PINS
 * ---------------------------
 *   1. The mode is OFF by default - a normal dev session keeps its logs.
 *   2. With the mode ON, `[PV]` lines do NOT reach the console.
 *   3. With the mode ON, the lines are NOT LOST: they land in a bounded
 *      ring that can be read back.
 *   4. With the mode ON, the perf probe is disarmed even if it was armed.
 *   5. The mode is reversible at runtime, with no reload.
 *   6. The ring is bounded - a long session cannot grow it without limit.
 *
 * RUN: node --import tsx --test tests/perf-mode.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	perfModeEnabled,
	setPerfMode,
	recordSuppressed,
	readSuppressed,
	clearSuppressed,
	__resetPerfModeForTests,
} from "../src/features/editor/utils/perf-mode";
import {
	pvLog,
	pvLogThrottled,
	__resetPreviewDiagForTests,
	__resetPreviewDiagThrottleForTests,
} from "../src/features/editor/bridge/preview-diag";
import {
	perfProbeEnabled,
	setPerfProbeEnabled,
	__resetPerfProbeMarksForTests,
} from "../src/features/editor/render/perf-probe";

/** Capture console output during `fn`; returns the printed lines. */
function captureConsole(fn: () => void): string[] {
	const lines: string[] = [];
	const origLog = console.log;
	const origWarn = console.warn;
	console.log = (...args: unknown[]) => {
		lines.push(args.map(String).join(" "));
	};
	console.warn = (...args: unknown[]) => {
		lines.push(args.map(String).join(" "));
	};
	try {
		fn();
	} finally {
		console.log = origLog;
		console.warn = origWarn;
	}
	return lines;
}

test("the mode is OFF by default", () => {
	__resetPerfModeForTests();
	assert.equal(
		perfModeEnabled(),
		false,
		"a normal dev session must keep its diagnostics",
	);
});

test("with the mode ON, [PV] lines do not reach the console", () => {
	__resetPerfModeForTests();
	__resetPreviewDiagForTests();
	__resetPreviewDiagThrottleForTests();
	setPerfMode(true);
	const lines = captureConsole(() => {
		pvLog("transport playing seq=7");
		pvLogThrottled("heartbeat", 1000, "transport playing seq=8");
	});
	assert.equal(
		lines.length,
		0,
		`the mode must silence the console, got ${lines.length} lines:\n${lines.join("\n")}`,
	);
});

test("with the mode ON, the lines are NOT lost", () => {
	__resetPerfModeForTests();
	__resetPreviewDiagForTests();
	__resetPreviewDiagThrottleForTests();
	clearSuppressed();
	setPerfMode(true);
	captureConsole(() => {
		pvLog("transport playing seq=7");
	});
	const suppressed = readSuppressed();
	assert.equal(suppressed.length, 1, "the line must be kept");
	assert.ok(
		suppressed[0].includes("transport playing seq=7"),
		`the kept line must carry its text: ${suppressed[0]}`,
	);
});

test("with the mode OFF, [PV] lines still print", () => {
	__resetPerfModeForTests();
	__resetPreviewDiagForTests();
	__resetPreviewDiagThrottleForTests();
	setPerfMode(false);
	const lines = captureConsole(() => {
		pvLog("transport playing seq=7");
	});
	assert.equal(lines.length, 1, "the mode must not silence a normal session");
	assert.ok(lines[0].startsWith("[PV] "), lines[0]);
});

test("the mode disarms the perf probe even when it was armed", () => {
	__resetPerfModeForTests();
	__resetPerfProbeMarksForTests();
	setPerfProbeEnabled(true);
	assert.equal(perfProbeEnabled(), true, "the probe can be armed");
	setPerfMode(true);
	assert.equal(
		perfProbeEnabled(),
		false,
		"the performance mode must disarm the probe: it brackets the per-frame upload",
	);
	setPerfMode(false);
	assert.equal(
		perfProbeEnabled(),
		true,
		"turning the mode off must re-arm the probe",
	);
	setPerfProbeEnabled(false);
});

test("the mode is reversible at runtime, with no reload", () => {
	__resetPerfModeForTests();
	setPerfMode(true);
	assert.equal(perfModeEnabled(), true);
	setPerfMode(false);
	assert.equal(perfModeEnabled(), false);
	setPerfMode(true);
	assert.equal(perfModeEnabled(), true);
});

test("the suppressed ring is bounded", () => {
	__resetPerfModeForTests();
	clearSuppressed();
	for (let i = 0; i < 2000; i++) {
		recordSuppressed(`line ${i}`);
	}
	const suppressed = readSuppressed();
	assert.ok(
		suppressed.length <= 500,
		`the ring must be bounded, got ${suppressed.length} entries`,
	);
	assert.ok(
		suppressed[suppressed.length - 1].includes("line 1999"),
		"the newest line must survive",
	);
});
