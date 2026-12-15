/**
 * TXT-001 — caption selection/target semantics.
 *
 * Regression contract: a caption panel must never edit captions the user
 * did not target. In particular the old "no selection => all captions"
 * fallback is forbidden.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	resolveCaptionTargets,
	captionScopeLabel,
	hasMixedValues,
} from "../src/features/editor/panels/utils/caption-targets";

const captions = new Set(["c1", "c2", "c3"]);
const isCaption = (id: string) => captions.has(id);

test("no selection and no active caption targets nothing (never all captions)", () => {
	const r = resolveCaptionTargets({ selection: [], activeClipId: null, isCaption });
	assert.deepEqual(r, { clipIds: [], source: "none" });
});

test("active caption is the sole target when nothing is explicitly selected", () => {
	const r = resolveCaptionTargets({ selection: [], activeClipId: "c2", isCaption });
	assert.deepEqual(r, { clipIds: ["c2"], source: "active" });
});

test("active non-caption targets nothing", () => {
	const r = resolveCaptionTargets({ selection: [], activeClipId: "v1", isCaption });
	assert.deepEqual(r, { clipIds: [], source: "none" });
});

test("explicit selection of captions wins over the active clip", () => {
	const r = resolveCaptionTargets({
		selection: ["c1", "c3"],
		activeClipId: "c2",
		isCaption,
	});
	assert.deepEqual(r, { clipIds: ["c1", "c3"], source: "selection" });
});

test("selection is filtered to captions and de-duplicated in order", () => {
	const r = resolveCaptionTargets({
		selection: ["v1", "c2", "c2", "c1"],
		activeClipId: null,
		isCaption,
	});
	assert.deepEqual(r.clipIds, ["c2", "c1"]);
});

test("selection containing only non-captions falls back to the active caption", () => {
	const r = resolveCaptionTargets({
		selection: ["v1", "t1"],
		activeClipId: "c3",
		isCaption,
	});
	assert.deepEqual(r, { clipIds: ["c3"], source: "active" });
});

test("scope label is null for zero/one target and explicit for many", () => {
	assert.equal(captionScopeLabel([]), null);
	assert.equal(captionScopeLabel(["c1"]), null);
	assert.equal(
		captionScopeLabel(["c1", "c2", "c3"]),
		"Showing first of 3 selected — edits apply to all 3",
	);
});

test("mixed values are detectable across targets; identical values are not mixed", () => {
	const same = {
		c1: { fontSize: 48, color: "#fff" },
		c2: { fontSize: 48, color: "#fff" },
	};
	assert.equal(hasMixedValues(same, ["c1", "c2"], ["fontSize", "color"]), false);

	const differ = {
		c1: { fontSize: 48, color: "#fff" },
		c2: { fontSize: 72, color: "#fff" },
	};
	assert.equal(hasMixedValues(differ, ["c1", "c2"], ["fontSize"]), true);
	assert.equal(hasMixedValues(differ, ["c1", "c2"], ["color"]), false);
	assert.equal(hasMixedValues(differ, ["c1"], ["fontSize"]), false);
});
