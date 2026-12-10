/**
 * tests/timeline-delete-ownership.test.ts
 *
 * D13: the marker layer and the ripple actions both listened on window for
 * Delete without stopping each other, so Shift+Delete with a marker selected
 * reached BOTH (marker removed AND ripple delete). The ownership rule now
 * lives in one module both handlers consult.
 *
 * No DOM implementation is available in this repo, so the interaction is
 * exercised through a minimal event-bus harness (the same listener order and
 * guards as the components) plus a source check that the components actually
 * call the shared rule.
 *
 * RUN: node --import tsx --test tests/timeline-delete-ownership.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	markerDeleteIntent,
	resolveTimelineDeleteOwner,
	rippleDeleteIntent,
} from "../src/features/editor/timeline/timeline-delete-ownership";

const HERE = dirname(fileURLToPath(import.meta.url));

/* Minimal window stand-in: ordered listeners + synchronous dispatch. */
function createWindow() {
	const listeners: Array<(e: FakeKeyEvent) => void> = [];
	return {
		addEventListener: (_type: string, fn: (e: FakeKeyEvent) => void) => listeners.push(fn),
		removeEventListener: (_type: string, fn: (e: FakeKeyEvent) => void) => {
			const i = listeners.indexOf(fn);
			if (i >= 0) listeners.splice(i, 1);
		},
		dispatch: (e: FakeKeyEvent) => {
			for (const fn of [...listeners]) fn(e);
		},
	};
}

interface FakeKeyEvent {
	key: string;
	shiftKey: boolean;
	prevented: boolean;
	preventDefault: () => void;
}

function keyEvent(key: string, shiftKey = false): FakeKeyEvent {
	const e: FakeKeyEvent = {
		key,
		shiftKey,
		prevented: false,
		preventDefault: () => {
			e.prevented = true;
		},
	};
	return e;
}

function runInteraction(key: string, shiftKey: boolean, markerSelected: boolean) {
	const win = createWindow();
	const hits = { marker: 0, ripple: 0 };
	// Registration order matches the mounted components: marker layer first,
	// ripple actions second; both are window bubble listeners.
	win.addEventListener("keydown", (e) => {
		if (markerSelected && markerDeleteIntent(e.key, e.shiftKey, true)) {
			hits.marker++;
			e.preventDefault();
		}
	});
	win.addEventListener("keydown", (e) => {
		if (rippleDeleteIntent(e.key, e.shiftKey)) {
			hits.ripple++;
			e.preventDefault();
		}
	});
	win.dispatch(keyEvent(key, shiftKey));
	return hits;
}

test("D13: Shift+Delete with a marker selected is owned by ripple only", () => {
	const hits = runInteraction("Delete", true, true);
	assert.deepEqual(hits, { marker: 0, ripple: 1 }, "the overlap must be gone");
});

test("D13: plain Delete removes the selected marker only", () => {
	assert.deepEqual(runInteraction("Delete", false, true), { marker: 1, ripple: 0 });
});

test("D13: no marker selected - Shift+Delete still reaches ripple", () => {
	assert.deepEqual(runInteraction("Delete", true, false), { marker: 0, ripple: 1 });
});

test("D13: plain Delete without a marker is not owned by either window handler", () => {
	assert.deepEqual(runInteraction("Delete", false, false), { marker: 0, ripple: 0 });
});

test("D13: non-Delete keys are not owned", () => {
	assert.deepEqual(runInteraction("a", false, true), { marker: 0, ripple: 0 });
});

test("D13: Shift+Backspace stays with the marker (ripple only claims Delete)", () => {
	assert.deepEqual(runInteraction("Backspace", true, true), { marker: 1, ripple: 0 });
});

test("D13: resolver matrix", () => {
	assert.equal(resolveTimelineDeleteOwner({ key: "Delete", shiftKey: true, markerSelected: true }), "ripple");
	assert.equal(resolveTimelineDeleteOwner({ key: "Delete", shiftKey: false, markerSelected: true }), "marker");
	assert.equal(resolveTimelineDeleteOwner({ key: "Backspace", shiftKey: false, markerSelected: true }), "marker");
	assert.equal(resolveTimelineDeleteOwner({ key: "Delete", shiftKey: false, markerSelected: false }), null);
});

test("D13: both components consult the shared rule (no drift)", () => {
	const marker = readFileSync(
		join(HERE, "../src/features/editor/panels/timeline-markers.tsx"),
		"utf8",
	);
	const ripple = readFileSync(
		join(HERE, "../src/features/editor/timeline/timeline-ripple-actions.ts"),
		"utf8",
	);
	assert.match(marker, /markerDeleteIntent\(e\.key, e\.shiftKey/);
	assert.match(ripple, /rippleDeleteIntent\(e\.key, e\.shiftKey\)/);
});
