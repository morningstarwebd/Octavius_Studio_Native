/**
 * tests/perf-probe.test.ts
 *
 * The perf probe is the single seam every Phase-0 instrument publishes into
 * (store-listener attribution, long-task attribution, shared-preview rate). It
 * has two contracts that must hold, and both are easy to break by accident:
 *
 *   1. IT IS OFF BY DEFAULT. Every caller is expected to guard its own work
 *      with `perfProbeEnabled()`, so a probe that reported `true` (or that
 *      published while disarmed) would silently tax the playback path it
 *      exists to measure.
 *   2. A SECTION IS REPLACED, NEVER MERGED. `mergePerfSection` is the one
 *      exception, and it exists for windowed instruments (the long-task
 *      sampler). Stale keys surviving into the next window would make a
 *      snapshot lie about the current second.
 *
 * RUN: node --import tsx --test tests/perf-probe.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	clearPerfSection,
	markSpan,
	marksOverlapping,
	mergePerfSection,
	perfProbeEnabled,
	publishPerfSection,
	setPerfProbeEnabled,
	takePerfProbeSnapshot,
	__resetPerfProbeMarksForTests,
} from "../src/features/editor/render/perf-probe";

function disarm(): void {
	(globalThis as unknown as { __octaviusPerf?: unknown }).__octaviusPerf = false;
}

function arm(): void {
	(globalThis as unknown as { __octaviusPerf?: unknown }).__octaviusPerf = true;
}

test("the probe is disarmed unless the window flag is exactly true", () => {
	disarm();
	assert.equal(perfProbeEnabled(), false);
	// Truthy-but-not-true must NOT arm it: `window.__octaviusPerf = 1` from a
	// stray paste should not turn on per-dispatch instrumentation.
	(globalThis as unknown as { __octaviusPerf?: unknown }).__octaviusPerf = 1;
	assert.equal(perfProbeEnabled(), false);
	(globalThis as unknown as { __octaviusPerf?: unknown }).__octaviusPerf = "true";
	assert.equal(perfProbeEnabled(), false);
	arm();
	assert.equal(perfProbeEnabled(), true);
	disarm();
});

test("setPerfProbeEnabled arms, disarms, and drops published sections", () => {
	disarm();
	setPerfProbeEnabled(true);
	publishPerfSection("demo", { a: 1 });
	assert.equal(takePerfProbeSnapshot().sections.demo?.a, 1);
	setPerfProbeEnabled(false);
	assert.equal(perfProbeEnabled(), false);
	assert.deepEqual(
		takePerfProbeSnapshot().sections,
		{},
		"disarming must not leave a stale snapshot behind",
	);
});

test("publishPerfSection replaces the whole section, so no key can go stale", () => {
	setPerfProbeEnabled(true);
	publishPerfSection("window", { count: 1, worstMs: 90 });
	publishPerfSection("window", { count: 2 });
	const section = takePerfProbeSnapshot().sections.window;
	assert.deepEqual(section, { count: 2 });
	assert.equal(
		(section as Record<string, unknown>).worstMs,
		undefined,
		"the previous window's worstMs must not survive into the new one",
	);
	setPerfProbeEnabled(false);
});

test("mergePerfSection updates keys in place and creates the section once", () => {
	setPerfProbeEnabled(true);
	mergePerfSection("long-tasks", { count: 1, totalMs: 10 });
	mergePerfSection("long-tasks", { count: 2 });
	const section = takePerfProbeSnapshot().sections["long-tasks"] as Record<string, unknown>;
	assert.equal(section.count, 2);
	assert.equal(section.totalMs, 10, "an untouched key survives a partial update");
	setPerfProbeEnabled(false);
});

test("publishing while disarmed is a no-op, not a buffered write", () => {
	disarm();
	publishPerfSection("ignored", { a: 1 });
	mergePerfSection("ignored", { b: 2 });
	assert.deepEqual(takePerfProbeSnapshot().sections, {});
});

test("clearPerfSection removes exactly one section", () => {
	setPerfProbeEnabled(true);
	publishPerfSection("a", { v: 1 });
	publishPerfSection("b", { v: 2 });
	clearPerfSection("a");
	const snapshot = takePerfProbeSnapshot().sections;
	assert.equal(snapshot.a, undefined);
	assert.deepEqual(snapshot.b, { v: 2 });
	setPerfProbeEnabled(false);
});

test("the snapshot is a copy: mutating it cannot corrupt the probe", () => {
	setPerfProbeEnabled(true);
	publishPerfSection("immutable", { nested: { v: 1 } });
	const first = takePerfProbeSnapshot();
	(first.sections.immutable as Record<string, unknown>).nested = { v: 999 };
	const second = takePerfProbeSnapshot();
	assert.deepEqual(second.sections.immutable, { nested: { v: 1 } });
	setPerfProbeEnabled(false);
});

test("markSpan runs the work whether or not the probe is armed", () => {
	__resetPerfProbeMarksForTests();
	disarm();
	let ran = 0;
	markSpan("disarmed", () => {
		ran += 1;
	});
	assert.equal(ran, 1, "the measured work must never be skipped");
	assert.deepEqual(marksOverlapping(0, Number.MAX_SAFE_INTEGER), []);

	arm();
	markSpan("armed", () => {
		ran += 1;
	});
	assert.equal(ran, 2);
	const marks = marksOverlapping(0, Number.MAX_SAFE_INTEGER);
	assert.equal(marks.length, 1);
	assert.equal(marks[0]?.name, "armed");
	setPerfProbeEnabled(false);
	__resetPerfProbeMarksForTests();
});

test("markSpan still runs the work when the body throws, and records the span", () => {
	__resetPerfProbeMarksForTests();
	setPerfProbeEnabled(true);
	assert.throws(() => {
		markSpan("throwing", () => {
			throw new Error("boom");
		});
	}, /boom/);
	const marks = marksOverlapping(0, Number.MAX_SAFE_INTEGER);
	assert.equal(
		marks.some((m) => m.name === "throwing"),
		true,
		"a throwing span must still be attributable",
	);
	setPerfProbeEnabled(false);
	__resetPerfProbeMarksForTests();
});

test("marksOverlapping attributes by time window, heaviest first", () => {
	__resetPerfProbeMarksForTests();
	setPerfProbeEnabled(true);
	const base = performance.now();
	markSpan("small", () => {});
	markSpan("large", () => {
		// Busy-wait inside the second span so it is genuinely longer.
		const until = performance.now() + 12;
		while (performance.now() < until) {
			/* spin */
		}
	});
	const marks = marksOverlapping(base - 10, performance.now() + 10, 6);
	assert.equal(marks[0]?.name, "large", "the heaviest overlapping span is reported first");
	setPerfProbeEnabled(false);
	__resetPerfProbeMarksForTests();
});

test("marksOverlapping excludes spans that ended before the window", () => {
	__resetPerfProbeMarksForTests();
	setPerfProbeEnabled(true);
	markSpan("ancient", () => {});
	// A window far in the future cannot overlap anything already recorded.
	assert.deepEqual(marksOverlapping(performance.now() + 10_000, performance.now() + 20_000), []);
	setPerfProbeEnabled(false);
	__resetPerfProbeMarksForTests();
});
