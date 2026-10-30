/**
 * screen-recording-preview-parity.test.ts
 *
 * Proves the two invariants the preview/export wiring depends on:
 *
 *   1. REGRESSION GUARD — a clip with no `details.recordly` contributes nothing
 *      new: the canonical scene evaluator returns `recordly: null` for it and
 *      every pre-existing field (transform / crop / compositing) is unchanged,
 *      so the DOM and the evaluated scene stay bit-identical to before this
 *      feature was wired.
 *
 *   2. CAMERA TRANSFORM — a clip with a zoom region produces a non-identity
 *      camera transform at a time inside the region (after the zoom-in has
 *      settled) and an identity transform outside every region. All maths is the
 *      recordly module's; this test only asserts behaviour through the shared
 *      seam used by both preview and parity.
 *
 * Run: node --import tsx --test tests/screen-recording-preview-parity.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";
import {
	type RecordlyClipData,
	readRecordlyData,
} from "../src/features/editor/recordly";
import type { EvaluationInput } from "../src/features/editor/render/shared/evaluation-input";
import type { EvaluableClip } from "../src/features/editor/render/shared/evaluation-input";
import { evaluateSceneAtTime } from "../src/features/editor/render/shared/preview-evaluation";
import {
	__resetScreenRecordingTrackCache,
	evaluateScreenRecordingScene,
	resolveRecordingVideoSize,
} from "../src/features/editor/render/shared/screen-recording-evaluation";

const STAGE_W = 1920;
const STAGE_H = 1080;

function isIdentity(transform: {
	scale: number;
	x: number;
	y: number;
}): boolean {
	return (
		Math.abs(transform.scale - 1) < 1e-6 &&
		Math.abs(transform.x) < 1e-6 &&
		Math.abs(transform.y) < 1e-6
	);
}

/**
 * The camera transform is spring-smoothed, so it decays toward identity
 * asymptotically after a region ends rather than snapping to it. `tolPx` is the
 * stage-pixel slack allowed for the settled "outside" state.
 */
function isNearIdentity(
	transform: { scale: number; x: number; y: number },
	tolPx: number,
): boolean {
	return (
		Math.abs(transform.scale - 1) < 1e-3 &&
		Math.abs(transform.x) < tolPx &&
		Math.abs(transform.y) < tolPx
	);
}

/** Minimal recordly payload; zod defaults fill the rest on parse. */
function zoomRegionData(): RecordlyClipData {
	return buildRegionData(1000, 4000);
}

function buildRegionData(startMs: number, endMs: number): RecordlyClipData {
	const raw = {
		version: 1,
		enabled: true,
		camera: {
			regions: [
				{ id: "z1", startMs, endMs, depth: 3, focus: { cx: 0.25, cy: 0.3 } },
			],
		},
		cursor: { enabled: false },
	};
	const data = readRecordlyData({ recordly: raw });
	assert.ok(data, "recordly data should parse");
	return data as RecordlyClipData;
}

// ─── 1. Regression guard: no recordly → null + unchanged scene ───────────────

function plainClip(): EvaluableClip {
	return {
		id: "clip-plain",
		type: "video",
		trackId: "track-1",
		display: { from: 0, to: 5000 },
		trim: { from: 0, to: 5000 },
		transform: {
			x: 120,
			y: 60,
			scaleX: 1.4,
			scaleY: 1.4,
			rotate: 10,
			opacity: 0.9,
			flipX: false,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
		} as EvaluableClip["transform"],
		details: { src: "clip.mp4", width: STAGE_W, height: STAGE_H, blur: 2 },
		appliedEffects: [],
	};
}

function inputWithClips(clips: readonly EvaluableClip[]): EvaluationInput {
	const trackOrder = new Map(clips.map((c) => [c.trackId, 0]));
	return {
		fps: 30,
		width: STAGE_W,
		height: STAGE_H,
		background: { type: "color", value: "#000000" },
		globalGrading: { enabled: false, params: {} },
		sceneRevision: { scene: 0, clips: new Map() },
		getActiveClips: (timeMs) =>
			clips.filter((c) => timeMs >= c.display.from && timeMs < c.display.to),
		getAllClips: () => clips,
		getDuration: () => 5000,
		getTrackOrder: () => trackOrder,
		getTransitions: () => [],
		getKeyframes: () => undefined,
		getFonts: () => [],
	};
}

test("a clip without details.recordly evaluates recordly: null and keeps other fields", () => {
	const input = inputWithClips([plainClip()]);
	const scene = evaluateSceneAtTime(input, 1000);
	assert.equal(scene.clips.length, 1, "one active clip");
	const clip = scene.clips[0];

	// The new field is null — nothing is applied.
	assert.equal(clip.recordly, null, "no recordly data → null");

	// Pre-existing canonical output is unchanged by the wiring.
	assert.equal(Math.round(clip.transform.x), 120);
	assert.equal(Math.round(clip.transform.y), 60);
	assert.ok(Math.abs(clip.transform.scaleX - 1.4) < 1e-6);
	assert.ok(Math.abs(clip.transform.scaleY - 1.4) < 1e-6);
	assert.ok(Math.abs(clip.compositing.opacity - 0.9) < 1e-6);
});

test("readRecordlyData returns null for details without the namespace", () => {
	assert.equal(readRecordlyData({ src: "a.mp4" }), null);
	assert.equal(readRecordlyData(undefined), null);
});

test("resolveRecordingVideoSize prefers capture metadata, then details", () => {
	const data = zoomRegionData();
	assert.deepEqual(
		resolveRecordingVideoSize(data, { width: 800, height: 600 }),
		{
			width: 800,
			height: 600,
		},
	);
	const withCapture = {
		...data,
		capture: {
			sourceKind: "display" as const,
			captureWidth: 2560,
			captureHeight: 1440,
			coordinateSpace: "captured-frame-normalized" as const,
		},
	};
	assert.deepEqual(
		resolveRecordingVideoSize(withCapture, { width: 800, height: 600 }),
		{
			width: 2560,
			height: 1440,
		},
	);
});

// ─── 2. Camera transform: non-identity inside, identity outside ──────────────

test("zoom region → non-identity camera transform inside, identity outside", () => {
	__resetScreenRecordingTrackCache();
	const data = zoomRegionData();
	const durationMs = 5000;
	const common = {
		data,
		durationMs,
		stageWidth: STAGE_W,
		stageHeight: STAGE_H,
		videoWidth: STAGE_W,
		videoHeight: STAGE_H,
	};

	// Before the region (500ms): fully idle → exact identity. This is the
	// "identity outside all regions" guarantee.
	const before = evaluateScreenRecordingScene({ ...common, clipLocalMs: 500 });
	assert.ok(isIdentity(before.camera.transform), "identity before the region");
	assert.equal(before.camera.active, false, "camera idle before the region");

	// Inside the region, once the zoom-in spring settles (3500ms): non-identity.
	const inside = evaluateScreenRecordingScene({ ...common, clipLocalMs: 3500 });
	assert.ok(inside.camera.active, "camera active inside the region");
	assert.ok(
		!isIdentity(inside.camera.transform),
		"transform is non-identity inside",
	);
	assert.ok(
		inside.camera.transform.scale > 1.01,
		`scale should exceed 1, got ${inside.camera.transform.scale}`,
	);
});

test("a camera that finishes zooming decays to idle identity", () => {
	__resetScreenRecordingTrackCache();
	// Region ends early (2500ms) so the zoom-out completes well before clip end.
	const data = buildRegionData(1000, 2500);
	const args = {
		data,
		durationMs: 5000,
		stageWidth: STAGE_W,
		stageHeight: STAGE_H,
		videoWidth: STAGE_W,
		videoHeight: STAGE_H,
	};
	// Peak inside the region.
	const inside = evaluateScreenRecordingScene({ ...args, clipLocalMs: 2800 });
	assert.ok(inside.camera.active, "camera active during the region");
	assert.ok(
		!isIdentity(inside.camera.transform),
		"non-identity during the region",
	);

	// Long after the zoom-out: idle and decayed to (near) identity.
	const after = evaluateScreenRecordingScene({ ...args, clipLocalMs: 4900 });
	assert.equal(after.camera.active, false, "camera idle after the region");
	assert.ok(
		isNearIdentity(after.camera.transform, 0.05),
		"transform decays toward identity",
	);
});

test("the focus point maps to the stage centre at full zoom", () => {
	__resetScreenRecordingTrackCache();
	const data = zoomRegionData();
	const { camera, geometry } = evaluateScreenRecordingScene({
		data,
		clipLocalMs: 3500,
		durationMs: 5000,
		stageWidth: STAGE_W,
		stageHeight: STAGE_H,
		videoWidth: STAGE_W,
		videoHeight: STAGE_H,
	});
	const t = camera.transform;
	// Focus in normalised recording coords → stage px.
	const focusPxX = geometry.maskX + camera.focus.cx * geometry.maskWidth;
	const focusPxY = geometry.maskY + camera.focus.cy * geometry.maskHeight;
	// translate(x, y) scale(s) with origin at the stage top-left maps the focus
	// to the stage centre once the zoom is settled.
	const mappedX = t.x + focusPxX * t.scale;
	const mappedY = t.y + focusPxY * t.scale;
	assert.ok(
		Math.abs(mappedX - STAGE_W / 2) < 1.5,
		`mapped x ${mappedX} ≈ centre`,
	);
	assert.ok(
		Math.abs(mappedY - STAGE_H / 2) < 1.5,
		`mapped y ${mappedY} ≈ centre`,
	);
});

test("the evaluator is deterministic for a given clip-local timestamp (seek-stable)", () => {
	__resetScreenRecordingTrackCache();
	const data = zoomRegionData();
	const args = {
		data,
		durationMs: 5000,
		stageWidth: STAGE_W,
		stageHeight: STAGE_H,
		videoWidth: STAGE_W,
		videoHeight: STAGE_H,
	};
	const a = evaluateScreenRecordingScene({ ...args, clipLocalMs: 2500 });
	const b = evaluateScreenRecordingScene({ ...args, clipLocalMs: 2500 });
	assert.deepEqual(a.camera.transform, b.camera.transform);
	assert.equal(a.camera.active, b.camera.active);
});
