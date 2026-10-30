/**
 * recordly cursor behaviour tests (part 2 of 2).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	type CursorSettings,
	type CursorTelemetryPoint,
} from "../src/features/editor/recordly";
import {
	DEFAULT_CURSOR,
	buildLoopedCursorTelemetry,
	evaluateCursor,
	getDisplayedTimelineEndMs,
	getDisplayedTimelineWindowMs,
	interpolateCursorPosition,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

const MOVE = "move" as const;

type Trip = [number, number, number];

const pts = (...p: Trip[]): CursorTelemetryPoint[] =>
	p.map(([t, cx, cy]) => ({ timeMs: t, cx, cy, interactionType: MOVE }));

const frame = (o: Partial<CursorSettings>, t: number, w = 1920, h = w) =>
	evaluateCursor({ ...DEFAULT_CURSOR, ...o }, t, w, h);

describe("looped playback", () => {
	const samples = pts(
		[0, 0.1, 0.1],
		[1000, 0.4, 0.3],
		[2000, 0.8, 0.6],
		[3000, 0.9, 0.9],
	);
	const trim = (startMs: number, endMs: number) => [
		{ id: "t", startMs, endMs },
	];
	const full = (t: ReturnType<typeof trim>) =>
		getDisplayedTimelineWindowMs(10000, t);
	const win = (startMs: number, endMs: number) =>
		getDisplayedTimelineWindowMs(10000, trim(startMs, endMs));

	it("returns the pointer to where the take began before repeating", () => {
		const looped = buildLoopedCursorTelemetry(samples, 4000);
		expect(looped.length).toBeGreaterThan(samples.length);
		expect(looped[0].timeMs).toBe(0);
		expect(looped[looped.length - 1].timeMs).toBeLessThanOrEqual(4000);
		for (let index = 1; index < looped.length; index += 1) {
			expect(looped[index].timeMs).toBeGreaterThanOrEqual(
				looped[index - 1].timeMs,
			);
		}
		const last = looped[looped.length - 1];
		expect(last.cx).toBeCloseTo(looped[0].cx, 3);
		expect(last.cy).toBeCloseTo(looped[0].cy, 3);
	});

	it("compresses the recorded path into the visible window", () => {
		const looped = buildLoopedCursorTelemetry(samples, 2000);
		const times = looped.map((sample) => sample.timeMs);
		expect(Math.min(...times)).toBe(0);
		expect(Math.max(...times)).toBeLessThanOrEqual(2000);
		expect(interpolateCursorPosition(looped, 2000)).not.toBeNull();
	});

	it("leaves the telemetry alone when the window holds no room", () => {
		expect(buildLoopedCursorTelemetry([], 1000)).toEqual([]);
		expect(buildLoopedCursorTelemetry(samples, 0)).toEqual(samples);
		expect(buildLoopedCursorTelemetry(samples, 1000, 5000)).toEqual(samples);
	});

	it("replays the pointer path for a time beyond the take", () => {
		const settings = { loop: true, telemetry: samples };
		const wrapped = frame(settings, 5000);
		const inside = frame(settings, 2000);
		expect(wrapped?.cx).toBeCloseTo(inside?.cx ?? 0, 6);
		expect(wrapped?.cy).toBeCloseTo(inside?.cy ?? 0, 6);
		expect(frame({ telemetry: samples }, 5000)?.cx).toBeCloseTo(0.9, 6);
	});

	it("derives the displayed window from the trim regions", () => {
		expect(full([])).toEqual({ startMs: 0, endMs: 10000 });
		expect(win(4000, 6000)).toEqual({ startMs: 0, endMs: 10000 });
		expect(win(0, 2000)).toEqual({ startMs: 2000, endMs: 10000 });
		expect(win(8000, 10000)).toEqual({ startMs: 0, endMs: 8000 });
		expect(getDisplayedTimelineEndMs(10000, trim(8000, 10000))).toBe(8000);
	});

	it("collapses the window when every millisecond is trimmed away", () => {
		expect(win(0, 10000)).toEqual({ startMs: 0, endMs: 0 });
		expect(getDisplayedTimelineWindowMs(0, [])).toEqual({
			startMs: 0,
			endMs: 0,
		});
	});
});
