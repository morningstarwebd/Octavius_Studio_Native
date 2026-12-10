/**
 * tests/snap-engine-hysteresis.test.ts
 *
 * D24 runtime reproduction: the hysteresis lock is state on the shared
 * SnapEngine singleton and is never reset at drag start, so a lock acquired
 * in one drag survives into the next one - even when the boundary it points
 * at no longer exists.
 *
 * RUN: node --import tsx --test tests/snap-engine-hysteresis.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { engineStore } from "../src/features/editor/engine/engine-core";
import { snapEngine } from "../src/features/editor/engine/subsystems/snap-engine";

function setPlayheadMs(timeMs: number) {
	engineStore.dispatch({ type: "SET_PLAYHEAD", payload: { timeMs } });
}

const PX_PER_MS = 1; // magnetic 20 ms, lock 2 ms, unlock 6 ms
const TRACK = "v1";

test("D24 repro: a lock acquired in one drag survives into the next", () => {
	snapEngine.clearLock();
	setPlayheadMs(500);
	// Drag 1: clip start 1 ms from the playhead -> hard lock.
	const first = snapEngine.magneticSnap(499, 100, PX_PER_MS, "moving", TRACK, { allowOverlap: true });
	assert.equal(first.locked, true, "drag 1 locks to the playhead");
	assert.equal(first.snapEdge, 500);

	// Between drags the boundary moves away; nothing resets the lock.
	setPlayheadMs(0);

	// Drag 2 starts ~500 ms from where the lock points - far outside the
	// magnetic zone - yet the stale lock is still maintained.
	const second = snapEngine.magneticSnap(498, 100, PX_PER_MS, "moving", TRACK, { allowOverlap: true });
	assert.equal(second.locked, true, "REPRODUCED: drag 2 inherits drag 1's lock");
	assert.equal(second.snapEdge, 500);
});

test("D24 fix primitive: clearing the lock at drag start restores correct snapping", () => {
	snapEngine.clearLock();
	setPlayheadMs(500);
	snapEngine.magneticSnap(499, 100, PX_PER_MS, "moving", TRACK, { allowOverlap: true });
	setPlayheadMs(0);

	snapEngine.clearLock(); // what beginClipDrag will do at gesture start
	const next = snapEngine.magneticSnap(498, 100, PX_PER_MS, "moving", TRACK, { allowOverlap: true });
	assert.equal(next.locked, false);
	assert.equal(next.snapEdge, null);
});

test("hysteresis still holds within one gesture", () => {
	snapEngine.clearLock();
	setPlayheadMs(500);
	const locked = snapEngine.magneticSnap(499, 100, PX_PER_MS, "moving", TRACK, { allowOverlap: true });
	assert.equal(locked.locked, true);

	// 4 ms away: inside the 6 ms unlock zone -> lock holds.
	const held = snapEngine.magneticSnap(504, 100, PX_PER_MS, "moving", TRACK, { allowOverlap: true });
	assert.equal(held.locked, true);
	assert.equal(held.position, 500);

	// 10 ms away: beyond the unlock threshold -> released.
	const released = snapEngine.magneticSnap(510, 100, PX_PER_MS, "moving", TRACK, { allowOverlap: true });
	assert.equal(released.locked, false);
});

test("D24 wiring: the clip-drag session resets the lock at gesture start", () => {
	// No DOM harness can drive a real pointer drag here, so the wiring that
	// makes the runtime behavior above correct is pinned at the source level.
	const here = dirname(fileURLToPath(import.meta.url));
	const code = readFileSync(
		join(here, "../src/features/editor/timeline/timeline-drag-session.ts"),
		"utf8",
	);
	const begin = code.slice(code.indexOf("const beginClipDrag"), code.indexOf("const cancelDrag"));
	assert.match(begin, /snapEngine\.clearLock\(\)/);
});
