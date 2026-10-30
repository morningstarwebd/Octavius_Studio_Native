/**
 * recordly camera behaviour tests (part 2 of 2).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	type CameraGeometry,
	type CameraSettings,
	type CursorTelemetryPoint,
	type ZoomDepth,
	type ZoomFocus,
	type ZoomRegion,
} from "../src/features/editor/recordly";
import {
	DEFAULT_CAMERA,
	DEFAULT_CAMERA_GEOMETRY,
	computeFocusFromTransform,
	computeZoomTransform,
	evaluateCameraAt,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

const CENTRE: ZoomFocus = { cx: 0.5, cy: 0.5 };

const NO_CURSOR = { telemetry: [] as CursorTelemetryPoint[], loop: false };

const DUR = 12000;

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

const at = (c: CameraSettings, t: number, cur = NO_CURSOR, dur = DUR) =>
	evaluateCameraAt(c, cur, dur, t);

describe("transform round trip", () => {
	const stage: CameraGeometry = {
		stageWidth: 1080,
		stageHeight: 1920,
		maskX: 54,
		maskY: 120,
		maskWidth: 972,
		maskHeight: 1680,
	};
	const focuses = [CENTRE, { cx: 0.22, cy: 0.78 }, { cx: 0.9, cy: 0.1 }];

	it("recovers the focus from the transform it produced", () => {
		for (const geometry of [DEFAULT_CAMERA_GEOMETRY, stage]) {
			for (const scale of [1.25, 2.2, 5]) {
				for (const focus of focuses) {
					const { x, y } = computeZoomTransform(geometry, scale, 1, focus);
					const back = computeFocusFromTransform(geometry, scale, x, y);
					expect(back.cx).toBeCloseTo(focus.cx, 6);
					expect(back.cy).toBeCloseTo(focus.cy, 6);
				}
			}
		}
	});

	it("centres the focused pixel on the stage at full strength", () => {
		const focus = { cx: 0.3, cy: 0.6 };
		const { scale, x } = computeZoomTransform(stage, 2.2, 1, focus);
		expect(scale).toBeCloseTo(2.2, 6);
		const focusPx = stage.maskX + focus.cx * stage.maskWidth;
		expect(x + focusPx * 2.2).toBeCloseTo(stage.stageWidth / 2, 6);
	});

	it("collapses to identity with no progress and a degenerate stage", () => {
		const idle = computeZoomTransform(DEFAULT_CAMERA_GEOMETRY, 5, 0, CENTRE);
		expect(idle.scale).toBe(1);
		expect(idle.x).toBeCloseTo(0, 9);
		expect(idle.y).toBeCloseTo(0, 9);
		const broken: CameraGeometry = {
			stageWidth: 0,
			stageHeight: 1080,
			maskX: 0,
			maskY: 0,
			maskWidth: 0,
			maskHeight: 1080,
		};
		expect(computeZoomTransform(broken, 4, 1, CENTRE)).toEqual({
			scale: 1,
			x: 0,
			y: 0,
		});
		expect(computeFocusFromTransform(broken, 4, 10, 10)).toEqual(CENTRE);
	});

	it("eases proportionally for progress between zero and one", () => {
		const f = { cx: 0.2, cy: 0.8 };
		const full = computeZoomTransform(DEFAULT_CAMERA_GEOMETRY, 3, 1, f);
		const half = computeZoomTransform(DEFAULT_CAMERA_GEOMETRY, 3, 0.5, f);
		expect(half.scale).toBeCloseTo(2, 6);
		expect(half.x).toBeCloseTo(full.x * 0.5, 6);
		expect(half.y).toBeCloseTo(full.y * 0.5, 6);
	});

	it("smooths the transform with the zoom spring instead of snapping", () => {
		const settings = classic([zoom("r", 3000, 9000, 4, { cx: 0.3, cy: 0.7 })]);
		const springy = { ...settings, classicMode: false };
		const scaleAt = (o: CameraSettings, t: number) => at(o, t).transform.scale;
		expect(scaleAt(settings, 3900)).toBeGreaterThan(1);
		expect(scaleAt(springy, 3900)).toBeLessThan(scaleAt(settings, 3900));
		expect(scaleAt(springy, 6000)).toBeCloseTo(2.2, 4);
	});
});
