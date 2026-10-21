/**
 * tests/diagnostics-rate-limit.test.ts
 *
 * THE REGRESSION THIS PINS
 * -------------------------
 * The Long Tasks API reports a duration but cannot name the JS that produced
 * it. The diagnostics module bridged that gap by emitting ONE `long-task`
 * event per observed task — and `emit()` printed one console line per event.
 *
 * That made the instrument the load it was measuring: in the dev build every
 * `console.log` is forwarded to the browser, on the SAME UI thread that must
 * acknowledge the shared-buffer presentation post. A sustained long-task
 * flood therefore starved the very frames it was diagnosing (the N14
 * investigation).
 *
 * The contract this file pins:
 *
 *   1. `long-task` events NEVER print a per-event console line.
 *   2. They are still delivered to subscribers, and still recorded in the
 *      bounded ring buffer — the evidence is not lost, only the flood.
 *   3. The per-second aggregate line carries the numbers the per-event lines
 *      used to carry: count, total duration, worst duration, worst mark.
 *   4. Other event types are NOT throttled: only the hot path is.
 *
 * RUN: node --import tsx --test tests/diagnostics-rate-limit.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	diagnostics,
	onDiagEvent,
	setDiagLevel,
	DiagLevel,
	noteLongTask,
	__flushLongTaskWindowForTests,
	__resetLongTaskWindowForTests,
} from "../src/features/editor/render/diagnostics";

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

test("a long-task flood prints NO per-event console line", () => {
	setDiagLevel(DiagLevel.BASIC);
	// A sustained flood: 200 long tasks, as the blocked UI thread produced.
	const lines = captureConsole(() => {
		for (let i = 0; i < 200; i++) {
			diagnostics.emit("long-task", {
				duration: 60 + i,
				startTime: i,
				name: "self",
				count: i + 1,
				marks: ["preview.shared.upload"],
				worstMark: "preview.shared.upload",
			});
		}
	});
	const perEvent = lines.filter((l) => l.includes("long-task"));
	assert.equal(
		perEvent.length,
		0,
		`long-task must never print per-event, got ${perEvent.length} lines:\n${perEvent.join("\n")}`,
	);
});

test("the flood is still delivered to subscribers (evidence is not lost)", () => {
	setDiagLevel(DiagLevel.BASIC);
	const seen: string[] = [];
	const off = onDiagEvent((e) => {
		if (e.type === "long-task") seen.push(e.type);
	});
	try {
		captureConsole(() => {
			for (let i = 0; i < 50; i++) {
				diagnostics.emit("long-task", { duration: 100 + i, startTime: i, name: "self" });
			}
		});
	} finally {
		off();
	}
	assert.equal(
		seen.length,
		50,
		"every long-task must still reach subscribers",
	);
});

test("the per-second aggregate carries count, total, worst and worst mark", () => {
	setDiagLevel(DiagLevel.BASIC);
	__resetLongTaskWindowForTests();
	const lines = captureConsole(() => {
		// Three long tasks, then force the 1-second window to flush. The
		// accumulation is the SAME function the Long Tasks observer calls, so
		// this is the production arithmetic, not a test re-implementation.
		noteLongTask(120, [{ name: "preview.shared.upload", duration: 120 }]);
		noteLongTask(60, []);
		noteLongTask(90, []);
		__flushLongTaskWindowForTests();
	});
	const summary = lines.find((l) => l.includes("long-tasks:"));
	assert.ok(summary, `expected an aggregate summary line, got:\n${lines.join("\n")}`);
	assert.ok(summary.includes("count=3"), summary);
	assert.ok(/totalMs=270(\.0)?ms/.test(summary), summary);
	assert.ok(/worstMs=120(\.0)?ms/.test(summary), summary);
	// The worst mark is carried when the probe is armed; the field is
	// present either way so a consumer can rely on its shape.
	assert.ok(summary.includes("worstMarks="), summary);
	assert.ok(summary.includes("preview.shared.upload"), summary);
});

test("other event types are NOT throttled", () => {
	setDiagLevel(DiagLevel.BASIC);
	const lines = captureConsole(() => {
		for (let i = 0; i < 20; i++) {
			diagnostics.emit("renderer-change", { from: "live", to: "cached", i });
		}
	});
	const hits = lines.filter((l) => l.includes("renderer-change"));
	assert.equal(
		hits.length,
		20,
		`only the long-task hot path is throttled, got ${hits.length}/20`,
	);
});

// ---------------------------------------------------------------------------
// The frame-skip warn: the same class of flood, on the playhead RAF loop
// ---------------------------------------------------------------------------

test("a frame-skip flood prints at most ONE warn per second", async () => {
	const { tickFrame, __resetFrameSkipThrottleForTests } = await import(
		"../src/features/editor/utils/debug-logger"
	);
	__resetFrameSkipThrottleForTests();

	const origNow = performance.now;
	let clock = 1_000;
	performance.now = () => clock;
	const lines = captureConsole(() => {
		// Twenty consecutive 100 ms gaps: the UI thread was blocked, so every
		// one of them is a frame skip. Each used to print its own warn.
		for (let i = 0; i < 20; i++) {
			clock += 100;
			tickFrame();
		}
	});
	performance.now = origNow;

	const warns = lines.filter((l) => l.includes("FRAME SKIP #"));
	// THE RATE LIMIT, expressed directly: at most one warn per simulated
	// second. Twenty 100 ms gaps span 2000 ms, so at most two warns — not
	// twenty.
	const simulatedMs = 20 * 100;
	const maxWarns = Math.ceil(simulatedMs / 1000);
	assert.ok(
		warns.length <= maxWarns,
		`at most one frame-skip warn per second (${maxWarns} for ${simulatedMs}ms), got ${warns.length}:\n${warns.join("\n")}`,
	);
	const summaries = lines.filter((l) => l.includes("FRAME SKIP SUMMARY"));
	assert.ok(
		summaries.length >= 1,
		`the aggregated summary must still be emitted, got:\n${lines.join("\n")}`,
	);
	assert.ok(summaries[0].includes("worstDeltaMs="), summaries[0]);
	assert.ok(summaries[0].includes("framesSinceLast="), summaries[0]);
});
