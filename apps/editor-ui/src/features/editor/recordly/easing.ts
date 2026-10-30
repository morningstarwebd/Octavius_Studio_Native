/**
 * Easing catalog used by zoom/camera animation.
 *
 * Re-derived from the documented behaviour contract (clean-room). The
 * `recordly` curve is the cubic-bezier(0.16, 1, 0.3, 1) ease-out used for
 * zoom region strength.
 */

import type { ZoomTransitionEasing } from "./types";

export function clamp01(value: number): number {
	return Math.max(0, Math.min(1, value));
}

export function clamp(value: number, min: number, max: number): number {
	return Math.max(min, Math.min(max, value));
}

function sampleCubicBezier(a1: number, a2: number, t: number): number {
	const oneMinusT = 1 - t;
	return (
		3 * a1 * oneMinusT * oneMinusT * t + 3 * a2 * oneMinusT * t * t + t * t * t
	);
}

function sampleCubicBezierDerivative(
	a1: number,
	a2: number,
	t: number,
): number {
	const oneMinusT = 1 - t;
	return (
		3 * a1 * oneMinusT * oneMinusT +
		6 * (a2 - a1) * oneMinusT * t +
		3 * (1 - a2) * t * t
	);
}

/** Solve x(t) for the requested progress, then return y(t). */
export function cubicBezier(
	x1: number,
	y1: number,
	x2: number,
	y2: number,
	t: number,
): number {
	const targetX = clamp01(t);
	let solvedT = targetX;

	for (let i = 0; i < 8; i += 1) {
		const currentX = sampleCubicBezier(x1, x2, solvedT) - targetX;
		const derivative = sampleCubicBezierDerivative(x1, x2, solvedT);
		if (Math.abs(currentX) < 1e-6 || Math.abs(derivative) < 1e-6) break;
		solvedT -= currentX / derivative;
	}

	let lower = 0;
	let upper = 1;
	solvedT = clamp01(solvedT);
	for (let i = 0; i < 10; i += 1) {
		const currentX = sampleCubicBezier(x1, x2, solvedT);
		if (Math.abs(currentX - targetX) < 1e-6) break;
		if (currentX < targetX) lower = solvedT;
		else upper = solvedT;
		solvedT = (lower + upper) / 2;
	}

	return sampleCubicBezier(y1, y2, solvedT);
}

export function easeOutZoom(t: number): number {
	return cubicBezier(0.16, 1, 0.3, 1, t);
}

export function easeOutExpo(t: number): number {
	const clamped = clamp01(t);
	return clamped === 1 ? 1 : 1 - 2 ** (-7 * clamped);
}

export function easeInOutCubic(t: number): number {
	const x = clamp01(t);
	return x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2;
}

export function easeOutCubic(t: number): number {
	return 1 - (1 - clamp01(t)) ** 3;
}

export function smoothStep(t: number): number {
	const x = clamp01(t);
	return x * x * (3 - 2 * x);
}

export function applyZoomEasing(
	easing: ZoomTransitionEasing,
	t: number,
): number {
	const x = clamp01(t);
	switch (easing) {
		case "linear":
			return x;
		case "smooth":
			return smoothStep(x);
		case "snappy":
			return easeOutCubic(x);
		case "glide":
			return easeInOutCubic(x);
		default:
			return easeOutZoom(x);
	}
}
