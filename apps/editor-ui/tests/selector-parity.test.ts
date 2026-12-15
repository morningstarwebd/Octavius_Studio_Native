/**
 * tests/selector-parity.test.ts
 *
 * Parity contract for the three aligned selectors (plan V2 Phase 1, Lock 2).
 *
 * THE CONTRACT (both engines must agree, deterministically):
 *   1. clip-at-playhead: among clips covering t, the LATEST start wins;
 *      `transition`-type clips are never returned.
 *   2. ordered-tracks: root-sequence trackIds order, ties broken by group rank
 *      (video 0 < audio 1 < text 2 < subtitle 3), then by `order`.
 *   3. track-clips: ONLY ids listed in track.clipIds (authoritative membership),
 *      sorted by display.from.
 *
 * TDD: these were written BEFORE the alignment fix. Failures below prove the
 * live divergence; the fix must turn them green on BOTH sides (see the mirror
 * tests in rust/engine/crates/octavius-core/src/selectors.rs).
 *
 * RUN: node --import tsx --test tests/selector-parity.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	selectClipAtPlayhead,
	selectOrderedTracks,
	selectTrackClips,
	selectDuration,
	selectCanvasSize,
} from "../src/features/editor/engine/selectors";
import type { Project } from "../src/features/editor/engine/engine-core";

function clip(
	id: string,
	type: string,
	trackId: string,
	from: number,
	to: number,
): Record<string, unknown> {
	return { id, type, trackId, display: { from, to }, details: {} };
}

function track(
	id: string,
	group: string,
	order: number,
	clipIds: string[],
	type = group === "audio" ? "audio" : group === "text" ? "text" : "video",
): Record<string, unknown> {
	return { id, type, group, name: id, order, clipIds };
}

/** Overlapping pair + a transition + a stray clip + mixed group/order. */
function fixture(): Project {
	return {
		clips: {
			// c1 inserted FIRST so first-hit order disagrees with latest-start.
			c1: clip("c1", "video", "v1", 0, 2000),
			c2: clip("c2", "video", "v1", 500, 1500),
			tr1: clip("tr1", "transition", "v1", 900, 1100),
			// c3 claims v1 but v1.clipIds does not list it: stray, must be excluded.
			c3: clip("c3", "video", "v1", 100, 200),
			a1: clip("a1", "audio", "a1", 0, 2000),
		},
		tracks: {
			// order values deliberately anti-correlated with group rank:
			// order-only sorting would put a1 first; group rank puts v1 first.
			v1: track("v1", "video", 1, ["c1", "c2"]),
			a1: track("a1", "audio", 0, ["a1"]),
			t1: track("t1", "text", 2, []),
		},
		sequences: {
			root: { id: "root", trackIds: ["v1", "a1", "t1"] },
		},
		rootSequenceId: "root",
		ui: { playheadTime: 1000, selection: [] },
	} as unknown as Project;
}

test("clip-at-playhead: latest start wins on overlap", () => {
	const p = fixture();
	const hit = selectClipAtPlayhead(p);
	assert.ok(hit, "expected a hit at t=1000");
	assert.equal(
		hit!.id,
		"c2",
		"c2 starts later (500 > 0) and must win deterministically, not by insertion order",
	);
});

test("clip-at-playhead: transition clips are never returned", () => {
	const p = fixture();
	p.ui!.playheadTime = 950;
	// Remove the overlapping video clips so ONLY the transition covers t.
	p.clips = { tr1: p.clips["tr1"] } as Project["clips"];
	const hit = selectClipAtPlayhead(p);
	assert.equal(hit, null, "a lone transition under the playhead must not be returned");
});

test("ordered-tracks: sequence order, then group rank, then order", () => {
	const ids = selectOrderedTracks(fixture()).map((t) => t.id);
	assert.deepEqual(
		ids,
		["v1", "a1", "t1"],
		"group rank (video<audio<text) beats raw order values (a1.order=0 < v1.order=1)",
	);
});

test("track-clips: membership from track.clipIds, sorted by start", () => {
	const ids = selectTrackClips("v1")(fixture()).map((c) => c.id);
	assert.deepEqual(
		ids,
		["c1", "c2"],
		"stray c3 (not in clipIds) must be excluded; rest sorted by display.from",
	);
});

test("track-clips: unknown track yields empty, never throws", () => {
	assert.deepEqual(selectTrackClips("missing")(fixture()), []);
});

test("duration: max display.to across clips (Rust select_duration)", () => {
	// Fixture content ends at 2000 (c1/a1); the stale sequence.duration must
	// NOT win — zoom-fit and transport must see real content length.
	assert.equal(selectDuration(fixture()), 2000);
});

test("duration: empty project falls back to sequence duration, then 10000", () => {
	const p = fixture();
	p.clips = {} as Project["clips"];
	(p.sequences as Record<string, unknown>)["root"] = { id: "root", duration: 42000 };
	assert.equal(selectDuration(p), 42000);
	delete (p.sequences as unknown as Record<string, Record<string, unknown>>)?.["root"]?.duration;
	assert.equal(selectDuration(p), 10000);
});

test("duration D5: effective = max(stored, ceil(contentEnd)) root-track scoped", () => {
	const p = fixture();
	(p.sequences as Record<string, any>)["root"].duration = 2000;
	p.clips["c1"] = clip("c1", "video", "v1", 0, 5000.5) as never;
	assert.equal(selectDuration(p), 5001);
	// A clip on a non-root-sequence track must not count.
	(p.clips as Record<string, unknown>)["x1"] = clip("x1", "video", "tx", 0, 9000);
	(p.tracks as Record<string, unknown>)["tx"] = track("tx", "video", 9, ["x1"]);
	assert.equal(selectDuration(p), 5001);
});

test("duration D5: clampPlayheadToContent allows reaching effective duration", async () => {
	const { clampPlayheadToContent } = await import("../src/features/editor/engine/engine-core/factories");
	const p = fixture();
	(p.sequences as Record<string, any>)["root"].duration = 2000;
	p.clips["c1"] = clip("c1", "video", "v1", 0, 5000) as never;
	assert.equal(clampPlayheadToContent(p, 4500), 4500);
});

test("canvas: sequence canvas when present, portrait 1080x1920 fallback otherwise", () => {
	const p = fixture();
	(p.sequences as Record<string, unknown>)["root"] = {
		id: "root",
		canvas: { width: 1920, height: 1080 },
	};
	assert.deepEqual(selectCanvasSize(p), { width: 1920, height: 1080 });
	const q = fixture();
	delete (q.sequences as Record<string, unknown>)["root"];
	assert.deepEqual(selectCanvasSize(q), { width: 1080, height: 1920 });
});
