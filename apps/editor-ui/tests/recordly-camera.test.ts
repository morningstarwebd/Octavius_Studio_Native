/**
 * recordly camera behaviour tests (part 1 of 2).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	type CameraSettings,
	type CursorTelemetryPoint,
	type ZoomDepth,
	type ZoomFocus,
	type ZoomRegion,
} from "../src/features/editor/recordly";
import {
	CAMERA_TRACK_STEP_MS,
	DEFAULT_CAMERA,
	IDLE_CAMERA,
	buildCameraTrack,
	evaluateCameraAt,
	findDominantRegion,
	recenterFocusWhenCursorLeavesSafeZone,
	sampleCameraTrack,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

const CENTRE: ZoomFocus = { cx: 0.5, cy: 0.5 };

const MOVE = "move" as const;

const NO_CURSOR = { telemetry: [] as CursorTelemetryPoint[], loop: false };

const DUR = 12000;

type Trip = [number, number, number];

const cam = (o: Partial<CameraSettings> = {}): CameraSettings => ({
	...DEFAULT_CAMERA,
	...o,
});

const zoom = (
	id: string,
	startMs: number,
	endMs: number,
	depth: ZoomDepth = 3,
	focus: ZoomFocus = CENTRE,
): ZoomRegion => ({ id, startMs, endMs, depth, focus });

const classic = (r: ZoomRegion[], o: Partial<CameraSettings> = {}) =>
	cam({ regions: r, classicMode: true, cursorFollow: false, ...o });

const pts = (...p: Trip[]): CursorTelemetryPoint[] =>
	p.map(([t, cx, cy]) => ({ timeMs: t, cx, cy, interactionType: MOVE }));

const moves = (...p: Trip[]) => ({ telemetry: pts(...p), loop: false });

const at = (c: CameraSettings, t: number, cur = NO_CURSOR, dur = DUR) =>
	evaluateCameraAt(c, cur, dur, t);

describe("camera track determinism", () => {
	const regions = [
		zoom("a", 2000, 6000, 3, { cx: 0.35, cy: 0.4 }),
		zoom("b", 7000, 10000, 5, { cx: 0.8, cy: 0.7 }),
	];
	const camera = cam({ regions });
	const track = buildCameraTrack(camera, NO_CURSOR, DUR);
	const sample = (t: number) => sampleCameraTrack(track, t);

	it("steps the track at one sixtieth of a second", () => {
		expect(track.stepMs).toBeCloseTo(CAMERA_TRACK_STEP_MS, 9);
		expect(track.count).toBe(Math.floor(DUR / CAMERA_TRACK_STEP_MS) + 1);
		expect(track.regionIds).toEqual(["a", "b"]);
	});

	it("repeats the same frame for the same time, however sampled", () => {
		for (const t of [0, 1234.5, 3600, 8123.4, 11999]) {
			expect(sample(t)).toEqual(sample(t));
		}
		const forward: string[] = [];
		for (let t = 0; t <= DUR; t += 997) {
			forward.push(JSON.stringify(sample(t)));
		}
		const backward: string[] = [];
		for (let i = forward.length - 1; i >= 0; i -= 1) {
			backward[i] = JSON.stringify(sample(i * 997));
		}
		expect(backward).toEqual(forward);
	});

	it("agrees with the one-shot helper at any time", () => {
		for (const t of [700, 2600, 5200, 9400]) {
			expect(at(camera, t)).toEqual(sample(t));
		}
	});

	it("stays deterministic under cursor-follow telemetry", () => {
		const cursor = moves([0, 0.2, 0.3], [3000, 0.55, 0.5], [6000, 0.9, 0.85]);
		const follow = cam({ regions, cursorFollow: true });
		const walked = buildCameraTrack(follow, cursor, DUR);
		const pick = (t: number) => sampleCameraTrack(walked, t);
		expect(pick(5000)).toEqual(pick(5000));
		expect(at(follow, 5000, cursor)).toEqual(pick(5000));
	});

	it("clamps out-of-range sample times to the first and last frame", () => {
		const short = buildCameraTrack(cam(), NO_CURSOR, 500);
		const pick = (t: number) => sampleCameraTrack(short, t);
		expect(pick(-4000)).toEqual(pick(0));
		expect(pick(900000)).toEqual(pick(500));
	});

	it("reports the idle camera when the clip has no zoom regions", () => {
		for (const t of [0, 1500, 4200, 8000]) {
			expect(at(cam(), t, NO_CURSOR, 9000)).toEqual(IDLE_CAMERA);
		}
	});
});

describe("zoom strength envelope", () => {
	const region = zoom("solo", 3000, 9000);
	const camera = classic([region]);
	const strength = (t: number, s = camera) => at(s, t).strength;

	it("is off before the region and easing by the time it opens", () => {
		expect(strength(2000)).toBe(0);
		expect(strength(2900)).toBe(0);
		expect(strength(3000)).toBeGreaterThan(0);
	});

	it("reaches full strength 1.5s in and holds it to the end", () => {
		expect(strength(3500)).toBeLessThan(1);
		for (const t of [4500, 5000, 7000, 9000]) {
			expect(strength(t)).toBeCloseTo(1, 6);
		}
	});

	it("eases in front-loaded rather than linearly", () => {
		expect(strength(3750)).toBeGreaterThan(0.5);
		expect(strength(3750)).toBeLessThan(1);
	});

	it("keeps easing out after the region closes and lands on zero", () => {
		expect(strength(9200)).toBeLessThan(1);
		expect(strength(9200)).toBeGreaterThan(0);
		expect(strength(10016)).toBeLessThan(1e-6);
		expect(strength(11000)).toBe(0);
	});

	it("honours a shortened zoom-in duration", () => {
		const fast = classic([region], { zoomInDurationMs: 500 });
		expect(strength(3500, fast)).toBeCloseTo(1, 6);
		expect(strength(3500)).toBeLessThan(1);
	});

	it("shortens the reach of a shortened zoom-out duration", () => {
		const quick = classic([region], { zoomOutDurationMs: 100 });
		expect(strength(9010, quick)).toBeLessThan(strength(9010));
		expect(strength(9200, quick)).toBe(0);
	});

	it("never peaks for a region shorter than the transitions", () => {
		const tiny = classic([zoom("tiny", 4000, 4200, 4)]);
		const peaks = [4100, 4150, 4200, 4250].map((t) => at(tiny, t).strength);
		expect(Math.max(...peaks)).toBeGreaterThan(0);
		expect(Math.max(...peaks)).toBeLessThan(1);
	});

	it("applies the region depth to the reported scale", () => {
		const deep = classic([zoom("deep", 3000, 9000, 6)]);
		expect(at(deep, 5000).regionId).toBe("deep");
		expect(at(deep, 5000).active).toBe(true);
		expect(at(deep, 5000).scale).toBeCloseTo(5, 6);
	});

	it("reports motion blur only while a zoom is on screen", () => {
		const blurry = classic([region], { zoomMotionBlur: 0.4 });
		const blur = (t: number) => at(blurry, t).motionBlur;
		expect(blur(5000)).toBe(0.4);
		expect(blur(2000)).toBe(0);
		expect(blur(11500)).toBe(0);
	});
});

describe("dominant region resolution", () => {
	const camera = cam({ connectZooms: false });
	const best = (r: ZoomRegion[], t: number) => findDominantRegion(r, t, camera);

	it("picks the stronger of two overlapping regions", () => {
		const loud = zoom("loud", 1000, 8000, 6);
		const quiet = zoom("quiet", 3000, 4000, 1);
		expect(best([loud, quiet], 3500).region?.id).toBe("loud");
		expect(best([loud, quiet], 3500).strength).toBeCloseTo(1, 6);
	});

	it("breaks an equal-strength tie towards the later region", () => {
		const first = zoom("first", 1000, 4000, 2);
		const second = zoom("second", 2000, 5000, 4);
		// Both sit on their full-strength plateau at 3600ms.
		expect(best([first], 3600).strength).toBe(1);
		expect(best([second], 3600).strength).toBe(1);
		expect(best([first, second], 3600).region?.id).toBe("second");
		expect(best([second, first], 3600).region?.id).toBe("second");
	});

	it("returns an empty result outside every envelope", () => {
		const none = best([zoom("a", 1000, 2000)], 9000);
		expect(none).toEqual({
			region: null,
			strength: 0,
			blendedScale: null,
			transition: null,
		});
	});

	it("clamps the winning focus into the visible rectangle", () => {
		const edge = zoom("edge", 1000, 5000, 6, { cx: 1, cy: 0 });
		expect(best([edge], 3000).region?.focus).toEqual({ cx: 0.9, cy: 0.1 });
	});
});

describe("connected zoom bridging", () => {
	const a = zoom("a", 1000, 4000, 3, { cx: 0.25, cy: 0.25 });
	const near = zoom("near", 5000, 8000, 5, { cx: 0.75, cy: 0.75 });
	const connected = classic([a, near]);

	it("holds the next zoom locked while the gap is chained", () => {
		expect(at(connected, 4600).regionId).toBe("near");
		expect(at(connected, 4600).strength).toBeCloseTo(1, 6);
	});

	it("leaves an unconnected camera mid-transition instead", () => {
		const detached = { ...connected, connectZooms: false };
		expect(at(detached, 4600).regionId).toBe("a");
		expect(at(detached, 4600).strength).toBeGreaterThan(0);
		expect(at(detached, 4600).strength).toBeLessThan(1);
	});

	it("pans to the following focus across the bridge", () => {
		expect(at(connected, 4900).focus.cx).toBeGreaterThan(0.5);
	});

	it("leaves a wide gap unconnected", () => {
		const far = classic([
			a,
			zoom("far", 6000, 9000, 5, { cx: 0.75, cy: 0.75 }),
		]);
		expect(at(far, 4600).regionId).toBe("a");
		expect(at(far, 4600).strength).toBeLessThan(1);
	});
});

describe("cursor-follow safe zone", () => {
	const recenter = (c: ZoomFocus, scale: number, ratio?: number) =>
		recenterFocusWhenCursorLeavesSafeZone(CENTRE, c, scale, ratio);

	it("keeps the framing while the pointer stays inside the safe zone", () => {
		expect(recenter({ cx: 0.54, cy: 0.47 }, 5)).toEqual(CENTRE);
	});

	it("jumps to the pointer once it leaves, never past the edge", () => {
		expect(recenter({ cx: 0.8, cy: 0.5 }, 5)).toEqual({ cx: 0.8, cy: 0.5 });
		expect(recenter({ cx: 1.4, cy: -0.9 }, 5)).toEqual({ cx: 0.9, cy: 0.1 });
	});

	it("shrinks the safe zone as the zoom level drops", () => {
		expect(recenter({ cx: 0.4, cy: 0.5 }, 1.25)).toEqual(CENTRE);
		expect(recenter({ cx: 0.4, cy: 0.5 }, 5).cx).toBeCloseTo(0.4, 6);
	});

	it("treats a bad ratio as default and a huge one as the maximum", () => {
		const c = { cx: 0.7, cy: 0.5 };
		expect(recenter(c, 5, Number.NaN)).toEqual(recenter(c, 5, 0.25));
		expect(recenter(c, 1.25, 0.9)).toEqual(recenter(c, 1.25, 0.49));
	});

	it("moves the tracked camera towards the pointer during the plateau", () => {
		const cursor = moves([4000, 0.5, 0.5], [4600, 0.8, 0.5]);
		const following = cam({
			regions: [zoom("r", 3000, 10000, 6)],
			cursorFollow: true,
		});
		expect(
			at({ ...following, cursorFollow: false }, 8500).focus.cx,
		).toBeCloseTo(0.5, 6);
		const tracked = at(following, 8500, cursor).focus.cx;
		expect(tracked).toBeGreaterThan(0.7);
		expect(tracked).toBeLessThanOrEqual(0.9);
	});

	it("freezes the follow framing once the zoom starts leaving", () => {
		const cursor = moves(
			[2000, 0.5, 0.5],
			[4200, 0.5, 0.5],
			[4400, 0.9, 0.5],
			[9200, 0.9, 0.5],
			[9400, 0.1, 0.9],
		);
		const following = cam({
			regions: [zoom("r", 3000, 9000, 6)],
			cursorFollow: true,
		});
		const track = buildCameraTrack(following, cursor, DUR);
		const plateau = sampleCameraTrack(track, 8000);
		const leaving = sampleCameraTrack(track, 9050);
		expect(plateau.focus.cx).toBeGreaterThan(0.8);
		expect(leaving.strength).toBeGreaterThan(0.01);
		expect(leaving.strength).toBeLessThan(0.99);
		expect(leaving.focus).toEqual(plateau.focus);
	});

	it("ignores the pointer in classic mode", () => {
		const cursor = moves([4000, 0.5, 0.5], [4600, 0.8, 0.5]);
		const settings = cam({
			regions: [zoom("r", 3000, 10000, 6)],
			classicMode: true,
		});
		expect(at(settings, 8500, cursor).focus).toEqual(CENTRE);
		expect(at(settings, 8500, cursor).transform.scale).toBeCloseTo(5, 5);
	});

	it("keeps a manual region on its authored focus", () => {
		const cursor = moves([4000, 0.5, 0.5], [4600, 0.85, 0.5]);
		const manual: ZoomRegion = {
			...zoom("man", 3000, 10000, 6),
			mode: "manual",
		};
		const following = cam({ regions: [manual], cursorFollow: true });
		expect(at(following, 8500, cursor).focus).toEqual(CENTRE);
	});
});
