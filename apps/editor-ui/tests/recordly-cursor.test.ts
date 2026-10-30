/**
 * recordly cursor behaviour tests (part 1 of 2).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	type CursorSettings,
	type CursorTelemetryPoint,
} from "../src/features/editor/recordly";
import {
	CURSOR_BASE_HEIGHT,
	CURSOR_REFERENCE_VIEWPORT_WIDTH,
	DEFAULT_CURSOR,
	clickEffectMetrics,
	computeCursorSwayRotation,
	cursorBounceScale,
	cursorStyleSizeMultiplier,
	evaluateCursor,
	getCursorViewportScale,
	getCursorVisualState,
	interpolateCursorPosition,
	normalizeClickEffectColor,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

const FRAME_MS = 1000 / 60;

const MOVE = "move" as const;

type Trip = [number, number, number];

const cp = (
	timeMs: number,
	interactionType: CursorTelemetryPoint["interactionType"] = MOVE,
	cx = 0.5,
	cy = 0.5,
): CursorTelemetryPoint => ({ timeMs, cx, cy, interactionType });

const pts = (...p: Trip[]): CursorTelemetryPoint[] =>
	p.map(([t, cx, cy]) => ({ timeMs: t, cx, cy, interactionType: MOVE }));

const byTime = (a: CursorTelemetryPoint, b: CursorTelemetryPoint) =>
	a.timeMs - b.timeMs;

const frame = (o: Partial<CursorSettings>, t: number, w = 1920, h = w) =>
	evaluateCursor({ ...DEFAULT_CURSOR, ...o }, t, w, h);

describe("telemetry interpolation", () => {
	const samples = pts([0, 0.1, 0.2], [1000, 0.6, 0.4], [2500, 0.9, 0.75]);
	const xy = (t: number, loop = false) => {
		const p = interpolateCursorPosition(samples, t, loop);
		return [Number(p?.cx?.toFixed(6)), Number(p?.cy?.toFixed(6))];
	};

	it("has nothing to show for an empty recording", () => {
		expect(interpolateCursorPosition([], 500)).toBeNull();
		expect(frame({ telemetry: [] }, 500)).toBeNull();
	});

	it("holds the ends of the track outside the recorded span", () => {
		expect(xy(-5000)).toEqual([0.1, 0.2]);
		expect(xy(9000)).toEqual([0.9, 0.75]);
	});

	it("walks the straight line between two samples", () => {
		expect(xy(500)).toEqual([0.35, 0.3]);
		expect(xy(1000)).toEqual([0.6, 0.4]);
		expect(xy(1750)).toEqual([0.75, 0.575]);
	});

	it("follows the pair it is bracketed by, not the list position", () => {
		const dense = pts(
			[0, 0, 0],
			[1000, 0.2, 0.2],
			[2000, 0.4, 0.4],
			[3000, 0.6, 0.6],
			[4000, 0.8, 0.8],
		);
		expect(interpolateCursorPosition(dense, 2500)).toEqual({
			cx: 0.5,
			cy: 0.5,
		});
	});

	it("resolves a duplicated timestamp to the newest entry at it", () => {
		const doubled = [...samples, cp(1000, MOVE, 0.99, 0.99)].sort(byTime);
		expect(interpolateCursorPosition(doubled, 1000)).toEqual({
			cx: 0.99,
			cy: 0.99,
		});
	});

	it("wraps the clock past the end only while looping", () => {
		expect(xy(3750, true)).toEqual(xy(1250));
		expect(xy(3750)).toEqual([0.9, 0.75]);
	});

	it("clamps a loop lookup before the recording to its first frame", () => {
		expect(xy(-800, true)).toEqual([0.1, 0.2]);
	});
});

describe("reference viewport sizing", () => {
	it("scales cursor metrics off the 1920px reference", () => {
		expect(CURSOR_REFERENCE_VIEWPORT_WIDTH).toBe(1920);
		expect(getCursorViewportScale(1920)).toBe(1);
		expect(getCursorViewportScale(960)).toBeCloseTo(0.5, 10);
		expect(getCursorViewportScale(3840)).toBeCloseTo(2, 10);
	});

	it("never reports a negative scale and honours the floor", () => {
		expect(getCursorViewportScale(0)).toBe(0);
		expect(getCursorViewportScale(-500)).toBe(0);
		expect(getCursorViewportScale(0, 0.35)).toBeCloseTo(0.35, 10);
		expect(getCursorViewportScale(480, 0.5)).toBeCloseTo(0.5, 10);
	});

	it("sizes the drawn cursor from size, reference height and viewport", () => {
		const telemetry = pts([0, 0.5, 0.5], [1000, 0.5, 0.5]);
		const scale = (size: number, w = 1920) =>
			frame({ size, telemetry }, 10, w)?.scale;
		expect(scale(3)).toBeCloseTo(3 * CURSOR_BASE_HEIGHT, 6);
		expect(scale(3, 960)).toBeCloseTo(3 * CURSOR_BASE_HEIGHT * 0.5, 6);
		expect(scale(0.25, 100)).toBe(8);
	});

	it("applies the per-style artwork normalisation", () => {
		const telemetry = pts([0, 0.5, 0.5], [1000, 0.5, 0.5]);
		expect(cursorStyleSizeMultiplier("tahoe")).toBe(1);
		expect(cursorStyleSizeMultiplier("unknown-cursor")).toBe(1);
		expect(cursorStyleSizeMultiplier("windows11")).toBeCloseTo(32 / 19.0625, 6);
		const base = frame({ style: "tahoe", telemetry }, 10)?.scale ?? 0;
		const win = frame({ style: "windows11", telemetry }, 10)?.scale ?? 0;
		expect(base).toBeCloseTo(84, 6);
		expect(win).toBeCloseTo(base * (32 / 19.0625), 4);
	});

	it("hides the cursor entirely when the layer is off", () => {
		const telemetry = pts([0, 0.5, 0.5], [1000, 0.5, 0.5]);
		expect(frame({ telemetry }, 10)).not.toBeNull();
		expect(frame({ telemetry, enabled: false }, 10)).toBeNull();
	});
});

describe("click bounce", () => {
	const clickAt = 1000;
	const samples = [cp(0, MOVE, 0.3, 0.3), cp(clickAt, "click"), cp(3000)];
	const vis = (t: number, src = samples) =>
		getCursorVisualState(src, t, 350, 600);
	const bounce = (t: number) => vis(t).clickBounceProgress;

	it("presses in and releases back to the resting size", () => {
		expect(bounce(clickAt)).toBe(1);
		expect(bounce(clickAt + 175)).toBeCloseTo(0.5, 6);
		expect(bounce(clickAt + 350)).toBe(0);
		expect(bounce(clickAt + 700)).toBe(0);
		expect(vis(0).clickSample).toBeNull();
	});

	it("scales the bounce with the clickBounce strength", () => {
		expect(cursorBounceScale(0.5, 0)).toBe(1);
		expect(cursorBounceScale(0.5, 2)).toBeCloseTo(1 - 0.08 * 2, 9);
		expect(cursorBounceScale(0, 5)).toBe(1);
		expect(cursorBounceScale(1, 5)).toBe(1);
	});

	it("never shrinks the pointer below three quarters of its size", () => {
		for (const strength of [0, 2, 5, 10, 20]) {
			for (let step = 0; step <= 20; step += 1) {
				const scale = cursorBounceScale(step / 20, strength);
				expect(scale).toBeGreaterThanOrEqual(0.72);
				expect(scale).toBeLessThanOrEqual(1 + 1e-12);
			}
		}
		expect(cursorBounceScale(0.5, 10)).toBeCloseTo(0.72, 9);
	});

	it("pushes the bounce through the rendered cursor height", () => {
		const resting = frame({ telemetry: samples }, clickAt + 1000)?.scale ?? 0;
		const pressed = frame({ telemetry: samples }, clickAt + 175)?.scale ?? 0;
		expect(pressed).toBeLessThan(resting);
	});

	it("counts every press kind but not the release", () => {
		for (const kind of [
			"click",
			"double-click",
			"right-click",
			"middle-click",
		] as const) {
			const pressed = [cp(0, MOVE, 0.2, 0.2), cp(500, kind), cp(2000)];
			expect(vis(600, pressed).clickSample?.interactionType).toBe(kind);
		}
		expect(vis(600, [cp(500, "mouseup"), cp(2000)]).clickSample).toBeNull();
	});

	it("reports the shape of the last plain movement, not of the press", () => {
		const typed = (
			timeMs: number,
			cursorType: CursorTelemetryPoint["cursorType"],
		): CursorTelemetryPoint => ({ timeMs, cx: 0.3, cy: 0.3, cursorType });
		const mixed = [
			{ ...typed(0, "arrow"), cx: 0.2, cy: 0.2 },
			typed(500, "text"),
			{ ...typed(600, "pointer"), interactionType: "click" as const },
			cp(2000, MOVE, 0.3, 0.3),
		];
		expect(vis(700, mixed).cursorType).toBe("text");
		expect(vis(100, mixed).cursorType).toBe("arrow");
		const shapeless: CursorTelemetryPoint[] = [{ timeMs: 0, cx: 0.5, cy: 0.5 }];
		expect(vis(10, shapeless).cursorType).toBe("arrow");
	});
});

describe("click effects", () => {
	const clickAt = 1000;
	const samples = [cp(0), cp(clickAt, "click"), cp(3000)];
	const effectAt = (kind: CursorSettings["clickEffect"], t: number) => {
		const settings = {
			telemetry: samples,
			clickEffect: kind,
			clickEffectDurationMs: 600,
		};
		return frame(settings, t)?.clickEffect ?? null;
	};

	it("waits for half of the bounce before revealing", () => {
		expect(effectAt("ripple", clickAt + 100)).toBeNull();
		expect(effectAt("ripple", clickAt + 175)?.progress).toBeCloseTo(1, 6);
	});

	it("counts the effect down over clickEffectDurationMs only", () => {
		const p = (t: number) => effectAt("spotlight", t)?.progress ?? 0;
		expect(p(clickAt + 475)).toBeCloseTo(0.5, 6);
		expect(p(clickAt + 774)).toBeGreaterThan(0);
		expect(effectAt("spotlight", clickAt + 775)).toBeNull();
		expect(effectAt("spotlight", clickAt + 5000)).toBeNull();
	});

	it("stays silent for the none style", () => {
		expect(effectAt("none", clickAt + 175)).toBeNull();
	});

	it("carries the configured kind, colour, scale and opacity", () => {
		const echo = effectAt("echo", clickAt + 200);
		expect(echo?.kind).toBe("echo");
		expect(echo?.color).toBe("#2563EB");
		const tuned = frame(
			{
				telemetry: samples,
				clickEffect: "echo",
				clickEffectColor: "#0f0",
				clickEffectScale: 2.5,
				clickEffectOpacity: 0.4,
			},
			clickAt + 200,
		);
		expect(tuned?.clickEffect).toMatchObject({
			color: "#00FF00",
			scale: 2.5,
			opacity: 0.4,
		});
	});

	it("expands and fades the ripple as the progress runs out", () => {
		const start = clickEffectMetrics("ripple", 100, 1, 1, 1);
		const middle = clickEffectMetrics("ripple", 100, 0.5, 1, 1);
		const end = clickEffectMetrics("ripple", 100, 0.05, 1, 1);
		expect(start.rippleRadius).toBeLessThan(middle.rippleRadius);
		expect(middle.rippleRadius).toBeLessThan(end.rippleRadius);
		expect(start.rippleAlpha).toBeGreaterThan(end.rippleAlpha);
		expect(end.alpha).toBeCloseTo(0.05, 6);
		expect(end.reveal).toBeCloseTo(0.95, 6);
	});

	it("keeps the spotlight rings inside the cursor footprint", () => {
		const at = clickEffectMetrics("spotlight", 80, 0.5, 1, 0.8);
		expect(at.outerRadius).toBeGreaterThan(at.innerRadius);
		expect(at.innerRadius).toBeGreaterThanOrEqual(at.baseRadius * 0.58);
		expect(at.dotRadius).toBeGreaterThanOrEqual(3);
		expect(at.alpha).toBeCloseTo(0.5 * 0.8, 6);
	});

	it("normalises short hex colours and rejects anything else", () => {
		expect(normalizeClickEffectColor("#abc")).toBe("#AABBCC");
		expect(normalizeClickEffectColor(" #1a2b3c ")).toBe("#1A2B3C");
		expect(normalizeClickEffectColor("#FF0000")).toBe("#FF0000");
		expect(normalizeClickEffectColor("red")).toBe("#2563EB");
		expect(normalizeClickEffectColor("#12345")).toBe("#2563EB");
		expect(normalizeClickEffectColor(undefined)).toBe("#2563EB");
		expect(normalizeClickEffectColor(42, "#FFFFFF")).toBe("#FFFFFF");
	});
});

describe("sway tilt", () => {
	const sway = (dx: number, dy: number, dt = FRAME_MS, s = 0.4) =>
		computeCursorSwayRotation(dx, dy, dt, s);

	it("is off when sway is disabled or the pointer barely moves", () => {
		expect(sway(50, 0, FRAME_MS, 0)).toBe(0);
		expect(sway(0.001, 0)).toBe(0);
		expect(sway(0, 0, FRAME_MS, 1)).toBe(0);
	});

	it("tilts with the direction of travel and saturates with speed", () => {
		const slow = sway(5, 0);
		const fast = sway(50, 0);
		expect(slow).toBeGreaterThan(0);
		expect(fast).toBeGreaterThan(slow);
		expect(sway(5000, 0)).toBeCloseTo(fast, 9);
		expect(sway(-50, 0)).toBeCloseTo(-fast, 9);
	});

	it("weighs vertical movement lighter than horizontal movement", () => {
		const horizontal = sway(50, 0);
		const vertical = sway(0, 50);
		expect(vertical).toBeGreaterThan(0);
		expect(vertical).toBeLessThan(horizontal);
		expect(vertical).toBeCloseTo(horizontal * 0.65, 9);
	});

	it("keeps the tilt inside the rotation budget for schema-legal sway", () => {
		for (const strength of [0.4, 1, 2]) {
			const rotation = sway(200, 120, FRAME_MS, strength);
			expect(rotation).toBeGreaterThan(0);
			const budget = (Math.PI / 18) * strength * 3;
			expect(rotation).toBeLessThanOrEqual(budget + 1e-9);
		}
	});

	it("falls back to one frame for a non-finite elapsed delta", () => {
		const expected = sway(50, 0);
		expect(sway(50, 0, Number.NaN)).toBeCloseTo(expected, 9);
		expect(sway(50, 0, 0)).toBeCloseTo(expected, 9);
	});

	it("shows up in the evaluated frame only while the pointer travels", () => {
		const moving = pts([0, 0.2, 0.5], [1000, 0.8, 0.5]);
		const still = pts([0, 0.5, 0.5], [1000, 0.5, 0.5]);
		const gliding = frame({ telemetry: moving, sway: 0.4 }, 500)?.rotation ?? 0;
		expect(gliding).toBeGreaterThan(0);
		expect(frame({ telemetry: still, sway: 0.4 }, 500)?.rotation).toBe(0);
	});
});
