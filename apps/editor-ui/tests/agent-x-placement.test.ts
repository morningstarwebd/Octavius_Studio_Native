import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-placement.test.ts — locked plan 05.3 (Phase 11).
 *
 * The executor must NOT parse natural-language phrases. The agent normalises
 * user language into a STRUCTURED placement before calling the tool:
 *
 *   { targetTrackId: "V2", placement: "end" }
 *   { targetTrackId: "V2", placement: "time", dropTimeMs: 10000 }
 *   { targetTrackId: "V2", placement: "playhead" }
 *
 * The executor then resolves deterministically:
 *   explicit track → use it
 *   no track + exactly one compatible track → derive it
 *   otherwise → ask (selection)
 *   placement time/playhead/end → resolve
 *   otherwise → ask (clarification)
 *
 * Complete requests must ask NOTHING.
 */
import {
	normalizePlacementArgs,
	type PlacementResolution,
	resolvePlacementInput,
} from "../src/features/editor/ai/tools/placement";

/** Narrow a resolution to the "must ask" branch. */
function askOf(res: PlacementResolution) {
	assert.ok("needsQuestion" in res, "expected a question, got a resolution");
	return res;
}

/** Narrow a resolution to the "resolved coordinates" branch. */
function coordsOf(res: PlacementResolution) {
	assert.ok(!("needsQuestion" in res), "expected resolved coordinates");
	return res;
}

const TRACKS = [
	{ id: "V1", kind: "video" },
	{ id: "V2", kind: "video" },
	{ id: "A1", kind: "audio" },
];

/** Track end times keyed by track id, as read from the engine at execute time. */
const ENDS = { V1: 9000, V2: 12000 };

test('"end of V2" needs no question: explicit track + end', () => {
	const raw = resolvePlacementInput(
		{ targetTrackId: "V2", placement: "end" },
		TRACKS,
		5000,
		ENDS,
	);
	assert.equal("needsQuestion" in raw, false);
	assert.deepEqual(coordsOf(raw), { targetTrackId: "V2", dropTimeMs: 12000 });
});

test('"V2 at 10 seconds" needs no question', () => {
	const raw = resolvePlacementInput(
		{ targetTrackId: "V2", placement: "time", dropTimeMs: 10000 },
		TRACKS,
		5000,
		ENDS,
	);
	assert.deepEqual(coordsOf(raw), { targetTrackId: "V2", dropTimeMs: 10000 });
});

test('"at the playhead" resolves the live playhead at execute time', () => {
	const raw = resolvePlacementInput(
		{ targetTrackId: "V2", placement: "playhead" },
		TRACKS,
		7421,
		ENDS,
	);
	assert.deepEqual(coordsOf(raw), { targetTrackId: "V2", dropTimeMs: 7421 });
});

test("no track + exactly one compatible video track derives it", () => {
	const raw = resolvePlacementInput(
		{ placement: "end" },
		[{ id: "V1", kind: "video" }],
		0,
		{ V1: 4000 },
	);
	assert.deepEqual(coordsOf(raw), { targetTrackId: "V1", dropTimeMs: 4000 });
});

test("several compatible tracks and no explicit one → ask (selection)", () => {
	const raw = resolvePlacementInput({ placement: "end" }, TRACKS, 0, ENDS);
	const out = askOf(raw);
	assert.equal(out.kind, "selection");
	assert.deepEqual(out.candidates?.map((c) => c.id), ["V1", "V2"]);
	assert.match(out.question ?? "", /which video track/i);
});

test("unknown placement → ask (clarification), never guess", () => {
	const raw = resolvePlacementInput({ targetTrackId: "V2" }, TRACKS, 0, ENDS);
	const out = askOf(raw);
	assert.equal(out.kind, "clarification");
	assert.deepEqual(out.missing, ["placement"]);
	assert.match(out.question ?? "", /playhead|end|specific time/i);
});

test('placement "time" without dropTimeMs asks rather than defaulting', () => {
	const raw = resolvePlacementInput(
		{ targetTrackId: "V2", placement: "time" },
		TRACKS,
		0,
		ENDS,
	);
	const out = askOf(raw);
	assert.equal(out.kind, "clarification");
	assert.deepEqual(out.missing, ["dropTimeMs"]);
});

test("an empty track with no recorded end starts at 0, not a guess", () => {
	const raw = resolvePlacementInput(
		{ targetTrackId: "V2", placement: "end" },
		TRACKS,
		0,
		{ V1: 9000 },
	);
	assert.deepEqual(coordsOf(raw), { targetTrackId: "V2", dropTimeMs: 0 });
});

test("an audio track is not a valid drop target", () => {
	const raw = resolvePlacementInput(
		{ targetTrackId: "A1", placement: "end" },
		TRACKS,
		0,
		{ A1: 3000 },
	);
	const out = askOf(raw);
	assert.equal(out.kind, "selection");
});

test("normalizePlacementArgs maps a track NAME to its id", () => {
	const out = normalizePlacementArgs(
		{ targetTrack: "V2", placement: "end" },
		TRACKS,
	);
	assert.equal(out.targetTrackId, "V2");
	// An audio track is not a legal drop target for this flow.
	assert.equal(
		normalizePlacementArgs({ targetTrack: "A1", placement: "end" }, TRACKS)
			.targetTrackId,
		undefined,
	);
});

test("normalizePlacementArgs rejects a free-text phrase as placement", () => {
	// The agent must normalise language BEFORE calling; a raw phrase is not a
	// valid structured value and must not be silently coerced.
	const out = normalizePlacementArgs(
		{ targetTrackId: "V2", placement: "at the end" },
		TRACKS,
	);
	assert.equal(out.placement, undefined);
});
