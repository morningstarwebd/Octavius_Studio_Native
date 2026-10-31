/**
 * Contract tests for matte revision pointers.
 *
 * A published revision is immutable, so a correction moves the project's
 * POINTERS to a new revision instead of rewriting pixels. These tests hold the
 * planning half to that model: both carriers of a reference move together, a
 * no-op bump produces no undo entry, and a reopened panel continues the set the
 * source clip already owns.
 */
import test from "node:test";
import assert from "node:assert/strict";

import {
	findMatteReferenceVersion,
	findSubjectMatteSet,
	planMatteRevisionBump,
} from "../src/features/editor/rotoscope/bridge/matte-revision-plan";
import type { Clip } from "../src/features/editor/engine/engine-core";

function clip(overrides: Partial<Record<string, unknown>> = {}): Clip {
	return {
		id: "clip-a",
		type: "video",
		trackId: "track-1",
		display: { from: 0, to: 1000 },
		trim: { from: 0, to: 1000 },
		details: {},
		...overrides,
	} as unknown as Clip;
}

function stampedClip(version: number, extra: Record<string, unknown> = {}): Clip {
	return clip({
		id: "subject-1",
		isRotoscopeSubject: true,
		rotoscopeMatteSetId: "set-a",
		rotoscopeMatteVersion: version,
		details: {
			isRotoscopeSubject: true,
			rotoscopeSourceClipId: "source-1",
			masks: {
				masks: [
					{ id: "matte-set-a", type: "matte", matteSetId: "set-a", matteVersion: version },
					{ id: "shape-1", type: "rectangle" },
				],
				activeMaskId: null,
			},
			...extra,
		},
	});
}

test("a bump moves the typed stamp and the canonical mask together", () => {
	const commands = planMatteRevisionBump(stampedClip(1), "set-a", 2);
	assert.equal(commands.length, 2);
	assert.deepEqual(commands[0], {
		type: "SET_CLIP_ROTOSCOPE_FLAGS",
		payload: { clipId: "subject-1", rotoscopeMatteVersion: 2 },
	});
	const update = commands[1] as unknown as {
		type: string;
		payload: { clipId: string; details: { masks: { masks: Record<string, unknown>[] } } };
	};
	assert.equal(update.type, "UPDATE_CLIP");
	const masks = update.payload.details.masks.masks;
	assert.equal(masks[0].matteVersion, 2);
	// Geometry masks are not the same thing and must survive untouched.
	assert.deepEqual(masks[1], { id: "shape-1", type: "rectangle" });
});

test("a clip already on the revision costs no undo entry", () => {
	assert.deepEqual(planMatteRevisionBump(stampedClip(2), "set-a", 2), []);
});

test("an unrelated clip is not touched", () => {
	assert.deepEqual(planMatteRevisionBump(stampedClip(1), "set-b", 2), []);
});

test("findMatteReferenceVersion reports the newest pointer across clips", () => {
	const older = stampedClip(1);
	const newer = { ...stampedClip(2), id: "subject-2" };
	assert.equal(findMatteReferenceVersion([older, newer], "set-a"), 2);
	assert.equal(findMatteReferenceVersion([older], "set-a"), 1);
	assert.equal(findMatteReferenceVersion([older], "set-b"), null);
});

test("a source clip continues the matte set it was already applied with", () => {
	const subject = stampedClip(3);
	assert.deepEqual(findSubjectMatteSet("source-1", [subject]), { setId: "set-a", version: 3 });
	// A different source, or a plain clip, has no adopted set.
	assert.equal(findSubjectMatteSet("source-2", [subject]), null);
	assert.equal(findSubjectMatteSet("source-1", [clip({ id: "plain" })]), null);
});

test("a subject without a recorded version adopts revision 1", () => {
	const subject = stampedClip(1);
	delete (subject as { rotoscopeMatteVersion?: number }).rotoscopeMatteVersion;
	assert.deepEqual(findSubjectMatteSet("source-1", [subject]), { setId: "set-a", version: 1 });
});
