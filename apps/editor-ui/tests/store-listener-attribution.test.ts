/**
 * tests/store-listener-attribution.test.ts
 *
 * Phase 0: `EngineStore` measured the cost of a dispatch but never attributed
 * it, so a 150ms main-thread block during playback could only be reported as
 * "SET_PLAYHEAD took 150ms" with no way to tell WHICH of the ~30 woken
 * subscribers was responsible. Attribution (per-listener cost by name, published
 * on the existing 1-second window) is what makes "eliminate the 50-150ms long
 * tasks" an actionable target rather than a guess.
 *
 * This pins the parts that are deterministic:
 *   - the attribution is keyed by an explicit subscription name;
 *   - a `skipPlayhead` subscriber is invisible to playhead notifications, and a
 *     playhead-aware one is not (the mechanism being measured must be the one
 *     that runs);
 *   - a slow listener is reported as the top cost, and the report lands on the
 *     1-second window the rest of the store telemetry already uses.
 *
 * The last one waits a real second on purpose: the window is time-based by
 * design (a per-dispatch report would itself be main-thread cost during
 * playback), so the test has to honour it rather than fake a clock.
 *
 * RUN: node --import tsx --test tests/store-listener-attribution.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { engineStore } from "../src/features/editor/engine/engine-core";
import { setPlayhead } from "../src/features/editor/engine/commands";
import { setPerfProbeEnabled, takePerfProbeSnapshot } from "../src/features/editor/render/perf-probe";

interface TopRow {
	name: string;
	calls: number;
	totalMs: number;
	maxMs: number;
}

function topRows(): TopRow[] {
	const section = takePerfProbeSnapshot().sections["store-listeners"] as
		| { top?: TopRow[] }
		| undefined;
	return section?.top ?? [];
}

/** Block the thread long enough to dominate a window's listener costs. */
function burn(ms: number): void {
	const until = performance.now() + ms;
	while (performance.now() < until) {
		/* spin */
	}
}

test("a playhead subscriber is woken and a skipping one is not", () => {
	const playheadAware: number[] = [];
	const playheadBlind: number[] = [];
	const offPlayhead = engineStore.subscribe(
		() => playheadBlind.push(1),
		{ skipPlayhead: true, name: "test.blind" },
	);
	const offAware = engineStore.subscribe(
		() => playheadAware.push(1),
		{ skipPlayhead: false, name: "test.aware" },
	);
	try {
		engineStore.dispatch(setPlayhead(1234));
		assert.equal(playheadAware.length, 1, "a playhead-aware listener must be woken");
		assert.equal(
			playheadBlind.length,
			0,
			"a skipPlayhead listener must not be woken by playhead churn",
		);
		// A structural change reaches both, which is what keeps the skip honest.
		engineStore.dispatch({ type: "SET_ZOOM", payload: { zoom: 0.004 } } as never);
		assert.equal(playheadBlind.length, 1);
		assert.equal(playheadAware.length, 2);
	} finally {
		offPlayhead();
		offAware();
	}
});

test("the slowest listener is reported by name, heaviest first", async () => {
	setPerfProbeEnabled(true);
	const offSlow = engineStore.subscribe(
		() => burn(30),
		{ skipPlayhead: false, name: "test.slow" },
	);
	const offCheap = engineStore.subscribe(
		() => burn(0.2),
		{ skipPlayhead: false, name: "test.cheap" },
	);
	try {
		for (let i = 0; i < 3; i++) engineStore.dispatch(setPlayhead(i));
		// The store publishes on a 1-second window; honour it.
		await new Promise((resolve) => setTimeout(resolve, 1100));
		const rows = topRows();
		const slow = rows.find((r) => r.name === "test.slow");
		const cheap = rows.find((r) => r.name === "test.cheap");
		assert.ok(slow, `test.slow missing from ${JSON.stringify(rows)}`);
		assert.ok(cheap, `test.cheap missing from ${JSON.stringify(rows)}`);
		assert.equal(slow.calls, 3, "one row per notification the listener received");
		assert.ok(
			slow.totalMs > cheap.totalMs,
			`slow ${slow.totalMs}ms should exceed cheap ${cheap.totalMs}ms`,
		);
		assert.ok(slow.maxMs >= 25, `the burn should be visible, saw ${slow.maxMs}ms`);
		// Heaviest first, so the report is readable top-down without sorting.
		const slowIndex = rows.findIndex((r) => r.name === "test.slow");
		const cheapIndex = rows.findIndex((r) => r.name === "test.cheap");
		assert.ok(slowIndex < cheapIndex, "rows must be ordered by total cost");
	} finally {
		offSlow();
		offCheap();
		setPerfProbeEnabled(false);
	}
});

test("a disarmed probe attributes nothing", async () => {
	setPerfProbeEnabled(false);
	const off = engineStore.subscribe(
		() => burn(30),
		{ skipPlayhead: false, name: "test.unarmed" },
	);
	try {
		for (let i = 0; i < 3; i++) engineStore.dispatch(setPlayhead(i));
		await new Promise((resolve) => setTimeout(resolve, 1100));
		assert.equal(
			topRows().some((r) => r.name === "test.unarmed"),
			false,
			"instrumentation must cost nothing while the probe is disarmed",
		);
	} finally {
		off();
	}
});
