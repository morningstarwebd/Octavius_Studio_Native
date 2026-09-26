/**
 * tests/selector-memoization-parity.test.ts
 *
 * Phase 2: `selectAllClips` and `selectClipAtPlayhead` stopped rebuilding on
 * every call (one-entry memo keyed on the `clips` map identity, plus a sorted
 * index for the playhead lookup). A memo is only safe if it returns exactly what
 * the original body returned — so this file pins the ORIGINAL implementations
 * beside the current ones and asserts they agree across the cases that matter:
 * overlap, id tie-break, transition exclusion, missing display ranges, the
 * empty timeline, and a mutation that changes the answer.
 *
 * It also pins the property the memo is bought for: a second call with the same
 * `clips` reference must not rebuild the array. If that regresses, the playback
 * cost comes back silently and no functional test notices.
 *
 * RUN: node --import tsx --test tests/selector-memoization-parity.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	selectAllClips,
	selectClipAtPlayhead,
} from "../src/features/editor/engine/selectors";
import type { Clip, Project } from "../src/features/editor/engine/engine-core";

function clip(
	id: string,
	type: string,
	from: number,
	to: number,
	extra: Record<string, unknown> = {},
): Record<string, unknown> {
	return { id, type, trackId: "v1", display: { from, to }, details: {}, ...extra };
}

/** The pre-Phase-2 body of `selectAllClips`, verbatim. */
function originalSelectAllClips(p: Project): Clip[] {
	const clips = (p?.clips ?? {}) as Record<string, Clip>;
	return Object.values(clips)
		.filter((c): c is Clip => !!c && c.display?.from != null && c.type !== "transition")
		.sort((a, b) => (a.display?.from ?? 0) - (b.display?.from ?? 0));
}

/** The pre-Phase-2 body of `selectClipAtPlayhead`, verbatim. */
function originalSelectClipAtPlayhead(p: Project): Clip | null {
	const t = p.ui?.playheadTime ?? 0;
	const clips = (p?.clips ?? {}) as Record<string, Clip>;
	const hits = Object.values(clips).filter(
		(c): c is Clip =>
			!!c && c.display?.from != null && c.display?.to != null &&
			c.type !== "transition" &&
			t >= c.display.from && t < c.display.to,
	);
	if (hits.length === 0) return null;
	hits.sort(
		(a, b) =>
			(a.display.from as number) - (b.display.from as number) ||
			(a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
	);
	return hits[hits.length - 1] as Clip;
}

function project(clips: Record<string, unknown>, playheadTime = 0): Project {
	return {
		clips,
		ui: { playheadTime },
	} as unknown as Project;
}

/** c1 inserted FIRST so first-hit order disagrees with latest-start. */
function overlappingFixture(): Record<string, unknown> {
	return {
		c1: clip("c1", "video", 0, 2000),
		c2: clip("c2", "video", 500, 1500),
		tr1: clip("tr1", "transition", 900, 1100),
		loose: clip("loose", "video", 4000, 4500),
	};
}

test("selectClipAtPlayhead: latest start wins on overlap, at every probe time", () => {
	const clips = overlappingFixture();
	for (const t of [-1, 0, 1, 499, 500, 900, 1099, 1100, 1499, 1500, 1999, 2000, 4000, 5000]) {
		const p = project(clips, t);
		assert.equal(
			selectClipAtPlayhead(p)?.id ?? null,
			originalSelectClipAtPlayhead(p)?.id ?? null,
			`divergence at t=${t}`,
		);
	}
});

test("selectClipAtPlayhead: the overlap winner is c2, never the earlier c1", () => {
	const p = project(overlappingFixture(), 1000);
	assert.equal(selectClipAtPlayhead(p)?.id, "c2");
});

test("selectClipAtPlayhead: a transition clip is never returned", () => {
	// The transition covers 900..1100 and the videos cover it too, so remove
	// the videos: only the transition remains in range.
	const p = project({ tr1: clip("tr1", "transition", 900, 1100) }, 1000);
	assert.equal(selectClipAtPlayhead(p), null);
});

test("selectClipAtPlayhead: equal starts are broken by id, deterministically", () => {
	const p = project(
		{
			zz: clip("zz", "video", 0, 2000),
			aa: clip("aa", "video", 0, 2000),
			mm: clip("mm", "video", 0, 2000),
		},
		500,
	);
	const expected = originalSelectClipAtPlayhead(p)?.id;
	assert.equal(selectClipAtPlayhead(p)?.id, expected);
	assert.equal(expected, "zz", "greatest id wins the tie");
	// Re-querying must agree with itself (the memo cannot reorder the answer).
	assert.equal(selectClipAtPlayhead(p)?.id, expected);
});

test("selectClipAtPlayhead: clips with an incomplete display range are skipped", () => {
	const clips = {
		noFrom: { id: "noFrom", type: "video", trackId: "v1", display: { to: 2000 }, details: {} },
		noTo: { id: "noTo", type: "video", trackId: "v1", display: { from: 0 }, details: {} },
		ok: clip("ok", "video", 0, 2000),
	};
	const p = project(clips, 500);
	assert.equal(selectClipAtPlayhead(p)?.id, originalSelectClipAtPlayhead(p)?.id);
	assert.equal(selectClipAtPlayhead(p)?.id, "ok");
});

test("selectClipAtPlayhead: a container that contains a clip-shaped value is skipped", () => {
	const clips = { ghost: null, ok: clip("ok", "video", 0, 2000) };
	const p = project(clips, 500);
	assert.equal(selectClipAtPlayhead(p)?.id, originalSelectClipAtPlayhead(p)?.id);
	assert.equal(selectClipAtPlayhead(p)?.id, "ok");
});

test("selectClipAtPlayhead: an empty timeline answers null, not a throw", () => {
	const p = project({}, 1234);
	assert.equal(selectClipAtPlayhead(p), null);
	assert.equal(selectClipAtPlayhead(p), originalSelectClipAtPlayhead(p));
});

test("selectClipAtPlayhead: a mutated clips map is re-read, not served stale", () => {
	const clips: Record<string, unknown> = { c1: clip("c1", "video", 0, 2000) };
	const p = project(clips, 1000);
	assert.equal(selectClipAtPlayhead(p)?.id, "c1");

	// Same time, a new map reference, an extra later-starting clip. A memo that
	// keyed on anything other than the map identity would answer `c1`.
	const mutated = { ...clips, c2: clip("c2", "video", 900, 2000) };
	const p2 = project(mutated, 1000);
	assert.equal(selectClipAtPlayhead(p2)?.id, "c2");
	assert.equal(selectClipAtPlayhead(p2)?.id, originalSelectClipAtPlayhead(p2)?.id);
});

test("selectClipAtPlayhead: moving the playhead inside one map re-answers", () => {
	// Same `clips` reference, different time — the result memo must not return
	// the previous time's clip.
	const clips: Record<string, unknown> = {
		c1: clip("c1", "video", 0, 1000),
		c2: clip("c2", "video", 2000, 3000),
	};
	const early = project(clips, 500);
	assert.equal(selectClipAtPlayhead(early)?.id, "c1");
	const late = project(clips, 2500);
	assert.equal(selectClipAtPlayhead(late)?.id, "c2");
	assert.equal(selectClipAtPlayhead(early)?.id, "c1", "and back again");
});

test("selectAllClips: ordering and membership match the original body", () => {
	const clips: Record<string, unknown> = {
		b: clip("b", "video", 100, 200),
		a: clip("a", "video", 0, 100),
		t: clip("t", "transition", 50, 150),
		c: clip("c", "video", 100, 300),
	};
	const p = project(clips);
	const actual = selectAllClips(p).map((c) => c.id);
	const expected = originalSelectAllClips(p).map((c) => c.id);
	assert.deepEqual(actual, expected);
	assert.deepEqual(actual, ["a", "b", "c"], "transitions excluded, sorted by from");
});

test("selectAllClips: equal starts keep the original stable order", () => {
	const clips: Record<string, unknown> = {
		first: clip("first", "video", 0, 100),
		second: clip("second", "video", 0, 100),
		third: clip("third", "video", 0, 100),
	};
	const p = project(clips);
	assert.deepEqual(
		selectAllClips(p).map((c) => c.id),
		originalSelectAllClips(p).map((c) => c.id),
	);
});

test("selectAllClips: a clips entry with no display.from is excluded", () => {
	const clips: Record<string, unknown> = {
		bad: { id: "bad", type: "video", trackId: "v1", details: {} },
		good: clip("good", "video", 0, 100),
	};
	const p = project(clips);
	assert.deepEqual(
		selectAllClips(p).map((c) => c.id),
		originalSelectAllClips(p).map((c) => c.id),
	);
	assert.deepEqual(selectAllClips(p).map((c) => c.id), ["good"]);
});

test("selectAllClips: the memo returns the SAME array for an unchanged clips map", () => {
	const p = project({ a: clip("a", "video", 0, 100) });
	const first = selectAllClips(p);
	const second = selectAllClips(p);
	assert.equal(
		first,
		second,
		"an unchanged clips map must not rebuild (this is the cost the memo buys)",
	);
});

test("selectAllClips: a new clips map is rebuilt", () => {
	const p1 = project({ a: clip("a", "video", 0, 100) });
	const before = selectAllClips(p1);
	const p2 = project({ a: clip("a", "video", 0, 100), b: clip("b", "video", 100, 200) });
	const after = selectAllClips(p2);
	assert.notEqual(before, after, "a changed map must not be served from the memo");
	assert.deepEqual(after.map((c) => c.id), ["a", "b"]);
});
