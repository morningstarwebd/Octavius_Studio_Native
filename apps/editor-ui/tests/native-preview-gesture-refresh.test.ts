/**
 * tests/native-preview-gesture-refresh.test.ts
 *
 * Regression for the effect-slider drag interaction (P4):
 *
 *   - drag ticks issue throttled preview-quality (`reason: "drag"`) renders
 *     WITHOUT a native revision (a batched gesture holds the revision flat,
 *     so follow renders cannot be revision-driven);
 *   - a mid-drag pause must NOT fire the trailing full-quality refresh
 *     (the evidenced ~94–96 ms `revision` renders during a drag) — it is
 *     deferred, and the owed refresh fires exactly once after release;
 *   - releasing a gesture that owes nothing issues nothing;
 *   - the end-of-batch revision after release yields exactly one
 *     full-quality refresh carrying the LATEST revision.
 *
 * RUN: node --import tsx --test tests/native-preview-gesture-refresh.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import {
	DRAG_PREVIEW_THROTTLE_MS,
	REVISION_REFRESH_DEBOUNCE_MS,
	__resetRevisionRefreshForTests,
	__setClockForTests,
	isEffectDragGestureActive,
	noteEffectDragTick,
	noteNativeProjectRevision,
	setEffectDragGestureActive,
} from "../src/features/editor/player/native-preview-revision";
import type { PreviewRefreshOpts } from "../src/features/editor/player/native-preview-scrub";

function sleep(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}

interface Recorder {
	issues: PreviewRefreshOpts[];
	issue: (opts: PreviewRefreshOpts) => void;
	rev: number;
	observeRev: () => number;
}

function recorder(): Recorder {
	const rec: Recorder = {
		issues: [],
		issue: (opts) => {
			rec.issues.push(opts);
		},
		rev: 100,
		observeRev: () => rec.rev,
	};
	return rec;
}

/** Virtual clock + clean module state per test. Returns the time setter. */
function setup(): { setNow: (ms: number) => void } {
	__resetRevisionRefreshForTests();
	let now = 10_000;
	__setClockForTests(() => now);
	return {
		setNow: (ms: number) => {
			now = ms;
		},
	};
}

function teardown(): void {
	__resetRevisionRefreshForTests();
	__setClockForTests(null);
}

function reasons(rec: Recorder): Array<string | undefined> {
	return rec.issues.map((o) => o.reason);
}

test("drag ticks throttle to preview-quality issues without revisions", () => {
	const { setNow } = setup();
	try {
		const rec = recorder();
		// Ten ticks in the same millisecond: exactly one issue.
		for (let i = 0; i < 10; i += 1) noteEffectDragTick(rec.issue);
		assert.equal(rec.issues.length, 1, "one issue per throttle window");
		assert.equal(rec.issues[0].reason, "drag", "ticks stay at preview quality");
		assert.equal(rec.issues[0].hardCancel, false, "ticks never cancel in flight");
		assert.equal(rec.issues[0].rev, undefined, "ticks are rev-less (batch holds rev flat)");

		// Inside the window: still throttled.
		setNow(10_000 + DRAG_PREVIEW_THROTTLE_MS - 1);
		noteEffectDragTick(rec.issue);
		assert.equal(rec.issues.length, 1);

		// Window elapsed: the newest value issues.
		setNow(10_000 + DRAG_PREVIEW_THROTTLE_MS);
		noteEffectDragTick(rec.issue);
		assert.equal(rec.issues.length, 2, "newest value wins after the window");
	} finally {
		teardown();
	}
});

test("trailing full refresh defers while the gesture is open, fires once at release", async () => {
	setup();
	try {
		const rec = recorder();
		setEffectDragGestureActive(true);
		assert.equal(isEffectDragGestureActive(), true);

		rec.rev = 101;
		noteNativeProjectRevision(["effects"], rec.issue, rec.observeRev);
		assert.deepEqual(reasons(rec), ["drag"], "leading edge stays at preview quality");

		// A mid-drag pause past the debounce: no full render may fire.
		await sleep(REVISION_REFRESH_DEBOUNCE_MS + 60);
		assert.deepEqual(
			reasons(rec),
			["drag"],
			"no full-quality revision render may fire mid-gesture",
		);

		// Release: the owed refresh fires exactly once.
		setEffectDragGestureActive(false, rec.issue, rec.observeRev);
		assert.equal(isEffectDragGestureActive(), false);
		await sleep(REVISION_REFRESH_DEBOUNCE_MS + 60);
		assert.deepEqual(
			reasons(rec),
			["drag", "revision"],
			"exactly one full refresh after release",
		);
		assert.equal(rec.issues[1].hardCancel, false);
	} finally {
		teardown();
	}
});

test("releasing a gesture that owes nothing issues nothing", async () => {
	setup();
	try {
		const rec = recorder();
		setEffectDragGestureActive(true);
		setEffectDragGestureActive(false);
		await sleep(REVISION_REFRESH_DEBOUNCE_MS + 60);
		assert.equal(rec.issues.length, 0, "no ticks, no deferral, no timer: silence");
		// Double-release is a safe no-op.
		setEffectDragGestureActive(false);
		await sleep(REVISION_REFRESH_DEBOUNCE_MS + 60);
		assert.equal(rec.issues.length, 0);
	} finally {
		teardown();
	}
});

test("end-of-batch revision after release yields one full refresh with the latest rev", async () => {
	setup();
	try {
		const rec = recorder();
		setEffectDragGestureActive(true);
		rec.rev = 101;
		noteNativeProjectRevision(["effects"], rec.issue, rec.observeRev);
		// Release before the trailing timer fires: no deferral happened.
		setEffectDragGestureActive(false);
		// The batch closes: one native event with the committed revision.
		rec.rev = 102;
		noteNativeProjectRevision(["effects"], rec.issue, rec.observeRev);
		await sleep(REVISION_REFRESH_DEBOUNCE_MS + 60);
		const full = rec.issues.filter((o) => o.reason === "revision");
		assert.equal(full.length, 1, "exactly one full refresh per gesture");
		assert.equal(full[0].rev, 102, "the committed revision is what renders");
	} finally {
		teardown();
	}
});

test("rapid revisions collapse to one trailing refresh with the newest rev", async () => {
	setup();
	try {
		const rec = recorder();
		rec.rev = 101;
		noteNativeProjectRevision(["effects"], rec.issue, rec.observeRev);
		rec.rev = 102;
		noteNativeProjectRevision(["effects"], rec.issue, rec.observeRev);
		rec.rev = 103;
		noteNativeProjectRevision(["effects"], rec.issue, rec.observeRev);
		await sleep(REVISION_REFRESH_DEBOUNCE_MS + 60);
		const full = rec.issues.filter((o) => o.reason === "revision");
		assert.equal(full.length, 1, "a burst costs one final refresh, never N");
		assert.equal(full[0].rev, 103, "the newest revision wins");
	} finally {
		teardown();
	}
});
