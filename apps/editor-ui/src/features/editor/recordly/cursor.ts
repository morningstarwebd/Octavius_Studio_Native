/**
 * Cursor sampling and visual state.
 *
 * Telemetry is a sparse list of `{ timeMs, cx, cy, interactionType,
 * cursorType }` samples. Evaluation is pure: preview and export sample the
 * same array with the same interpolation rules.
 */

import { clamp, clamp01 } from "./easing";
import { clampDeltaMs } from "./spring";
import type {
	CursorClickEffectStyle,
	CursorInteractionType,
	CursorTelemetryPoint,
	CursorType,
} from "./types";

export const CURSOR_REFERENCE_VIEWPORT_WIDTH = 1920;
/** Base cursor height in pixels at the 1920px reference viewport. */
export const CURSOR_BASE_HEIGHT = 28;
const CURSOR_SWAY_MAX_ROTATION = Math.PI / 18;
const CURSOR_SWAY_SPEED_REFERENCE = 1400;
const CURSOR_SWAY_VERTICAL_WEIGHT = 0.65;
const CURSOR_SWAY_INTENSITY_SCALE = 3;

export interface CursorPoint {
	cx: number;
	cy: number;
}

function wrapTime(
	samples: readonly CursorTelemetryPoint[],
	timeMs: number,
): number {
	if (samples.length < 2) return timeMs;
	const start = samples[0].timeMs;
	const end = samples[samples.length - 1].timeMs;
	const span = end - start;
	if (span <= 0) return timeMs;
	if (timeMs < start) return start;
	if (timeMs <= end) return timeMs;
	return start + ((timeMs - start) % span);
}

export function interpolateCursorPosition(
	samples: readonly CursorTelemetryPoint[],
	timeMs: number,
	loop = false,
): CursorPoint | null {
	if (!samples || samples.length === 0) return null;
	const t = loop ? wrapTime(samples, timeMs) : timeMs;

	if (t <= samples[0].timeMs) return { cx: samples[0].cx, cy: samples[0].cy };
	const last = samples[samples.length - 1];
	if (t >= last.timeMs) return { cx: last.cx, cy: last.cy };

	let lo = 0;
	let hi = samples.length - 1;
	while (lo < hi - 1) {
		const mid = (lo + hi) >> 1;
		if (samples[mid].timeMs <= t) lo = mid;
		else hi = mid;
	}

	const a = samples[lo];
	const b = samples[hi];
	const span = b.timeMs - a.timeMs;
	if (span <= 0) return { cx: a.cx, cy: a.cy };
	const progress = (t - a.timeMs) / span;
	return {
		cx: a.cx + (b.cx - a.cx) * progress,
		cy: a.cy + (b.cy - a.cy) * progress,
	};
}

export function getCursorViewportScale(
	viewportWidth: number,
	minimumScale = 0,
): number {
	return Math.max(
		minimumScale,
		Math.max(0, viewportWidth) / CURSOR_REFERENCE_VIEWPORT_WIDTH,
	);
}

export function computeCursorSwayRotation(
	dx: number,
	dy: number,
	deltaMs: number,
	sway: number,
): number {
	if (sway <= 0) return 0;
	const distance = Math.hypot(dx, dy);
	if (!Number.isFinite(distance) || distance < 0.01) return 0;
	const speed = distance / (clampDeltaMs(deltaMs) / 1000);
	const speedFactor = clamp(speed / CURSOR_SWAY_SPEED_REFERENCE, 0, 1);
	if (speedFactor <= 0) return 0;
	const directionalBias = clamp(
		(dx + dy * CURSOR_SWAY_VERTICAL_WEIGHT) / distance,
		-1,
		1,
	);
	return (
		directionalBias *
		speedFactor *
		CURSOR_SWAY_MAX_ROTATION *
		sway *
		CURSOR_SWAY_INTENSITY_SCALE
	);
}

const CLICK_TYPES: ReadonlySet<CursorInteractionType> = new Set([
	"click",
	"double-click",
	"right-click",
	"middle-click",
]);

function latestClick(
	samples: readonly CursorTelemetryPoint[],
	timeMs: number,
): CursorTelemetryPoint | null {
	for (let i = samples.length - 1; i >= 0; i -= 1) {
		const sample = samples[i];
		if (sample.timeMs > timeMs) continue;
		if (sample.interactionType && CLICK_TYPES.has(sample.interactionType))
			return sample;
	}
	return null;
}

function latestCursorType(
	samples: readonly CursorTelemetryPoint[],
	timeMs: number,
): CursorType {
	for (let i = samples.length - 1; i >= 0; i -= 1) {
		const sample = samples[i];
		if (sample.timeMs > timeMs) continue;
		if (sample.interactionType && CLICK_TYPES.has(sample.interactionType))
			continue;
		if (sample.cursorType) return sample.cursorType;
	}
	return "arrow";
}

export interface CursorVisualState {
	cursorType: CursorType;
	clickSample: CursorTelemetryPoint | null;
	clickBounceProgress: number;
	clickProgress: number;
}

export function getCursorVisualState(
	samples: readonly CursorTelemetryPoint[],
	timeMs: number,
	clickBounceDuration: number,
	clickEffectDurationMs: number,
): CursorVisualState {
	const click = latestClick(samples, timeMs);
	const ageMs = click
		? Math.max(0, timeMs - click.timeMs)
		: Number.POSITIVE_INFINITY;
	const effectDelayMs = clickBounceDuration * 0.5;
	const effectAgeMs = ageMs - effectDelayMs;

	const bounceProgress =
		click && ageMs <= clickBounceDuration
			? 1 - ageMs / Math.max(1, clickBounceDuration)
			: 0;
	const effectProgress =
		click && effectAgeMs >= 0 && effectAgeMs <= clickEffectDurationMs
			? 1 - effectAgeMs / Math.max(1, clickEffectDurationMs)
			: 0;

	return {
		cursorType: latestCursorType(samples, timeMs),
		clickSample: click,
		clickBounceProgress: clamp01(bounceProgress),
		clickProgress: clamp01(effectProgress),
	};
}

export function cursorBounceScale(
	bounceProgress: number,
	clickBounce: number,
): number {
	return Math.max(
		0.72,
		1 - Math.sin(bounceProgress * Math.PI) * (0.08 * clickBounce),
	);
}

/**
 * Measured asset-normalisation multipliers. These are facts about how tall the
 * platform cursor artwork is inside its canvas, not copied artwork. Procedural
 * clean-room shapes use the same normalisation so sizing matches the source.
 */
export const CURSOR_STYLE_SIZE_MULTIPLIERS: Record<string, number> = {
	macos: 851 / 958 / (386 / 746),
	tahoe: 1,
	"tahoe-inverted": 1,
	windows11: 32 / 19.0625,
};

export function cursorStyleSizeMultiplier(style: string): number {
	return CURSOR_STYLE_SIZE_MULTIPLIERS[style] ?? 1;
}

export interface ClickEffectMetrics {
	kind: CursorClickEffectStyle;
	reveal: number;
	alpha: number;
	baseRadius: number;
	strokeWidth: number;
	/** Ripple only. */
	rippleRadius: number;
	rippleAlpha: number;
	rippleStrokeWidth: number;
	/** Spotlight / echo. */
	outerRadius: number;
	innerRadius: number;
	dotRadius: number;
}

export function clickEffectMetrics(
	kind: CursorClickEffectStyle,
	cursorSize: number,
	progress: number,
	effectScale: number,
	effectOpacity: number,
): ClickEffectMetrics {
	const p = clamp01(progress);
	const reveal = 1 - p;
	const alpha = p * effectOpacity;
	const baseRadius = Math.max(12, cursorSize * 0.55 * effectScale);
	const strokeWidth = Math.max(2, cursorSize * 0.08);

	const eased = 1 - p ** 3;
	const fade = p ** 3;
	const rippleRadius = Math.max(0.5, eased * cursorSize * 1.95 * effectScale);
	const rippleAlpha = clamp(fade * 0.6 * effectOpacity, 0, 1);
	const rippleStrokeWidth = Math.max(1, 2 * fade);

	const outerRadius = baseRadius + reveal * cursorSize * 1.22 * effectScale;
	const innerRadius = Math.max(baseRadius * 0.58, outerRadius * 0.62);
	const dotRadius = Math.max(3, baseRadius * 0.18);

	return {
		kind,
		reveal,
		alpha,
		baseRadius,
		strokeWidth,
		rippleRadius,
		rippleAlpha,
		rippleStrokeWidth,
		outerRadius,
		innerRadius,
		dotRadius,
	};
}

/** Normalise a hex colour, expanding short form. Returns `fallback` when invalid. */
export function normalizeClickEffectColor(
	value: unknown,
	fallback = "#2563EB",
): string {
	if (typeof value !== "string") return fallback;
	const trimmed = value.trim();
	if (!/^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(trimmed)) return fallback;
	if (trimmed.length === 4) {
		const [r, g, b] = trimmed.slice(1).split("");
		return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
	}
	return trimmed.toUpperCase();
}

/** Sample the whole cursor visual at a source timestamp. */
export function evaluateCursor(
	settings: {
		enabled: boolean;
		loop: boolean;
		style: string;
		size: number;
		motionBlur: number;
		clickBounce: number;
		clickBounceDuration: number;
		clickEffect: CursorClickEffectStyle;
		clickEffectColor: string;
		clickEffectScale: number;
		clickEffectOpacity: number;
		clickEffectDurationMs: number;
		sway: number;
		telemetry: readonly CursorTelemetryPoint[];
	},
	timeMs: number,
	viewportWidth: number,
	canvasWidth: number,
): {
	visible: boolean;
	cx: number;
	cy: number;
	scale: number;
	rotation: number;
	cursorType: CursorType;
	clickEffect: {
		kind: CursorClickEffectStyle;
		progress: number;
		color: string;
		scale: number;
		opacity: number;
	} | null;
} | null {
	if (!settings.enabled) return null;
	const point = interpolateCursorPosition(
		settings.telemetry,
		timeMs,
		settings.loop,
	);
	if (!point) return null;

	const visual = getCursorVisualState(
		settings.telemetry,
		timeMs,
		settings.clickBounceDuration,
		settings.clickEffectDurationMs,
	);
	const viewportScale = getCursorViewportScale(viewportWidth);
	const baseHeight = Math.max(
		8,
		settings.size * CURSOR_BASE_HEIGHT * viewportScale,
	);
	const bounce = cursorBounceScale(
		visual.clickBounceProgress,
		settings.clickBounce,
	);
	const drawHeight =
		baseHeight * cursorStyleSizeMultiplier(settings.style) * bounce;

	// Sway is derived from the local telemetry delta so it is seek-stable.
	const before = interpolateCursorPosition(
		settings.telemetry,
		timeMs - 1000 / 60,
		settings.loop,
	);
	const rotation = before
		? computeCursorSwayRotation(
				(point.cx - before.cx) * canvasWidth,
				(point.cy - before.cy) * canvasWidth,
				1000 / 60,
				settings.sway,
			)
		: 0;

	return {
		visible: true,
		cx: point.cx,
		cy: point.cy,
		scale: drawHeight,
		rotation,
		cursorType: visual.cursorType,
		clickEffect:
			settings.clickEffect !== "none" && visual.clickProgress > 0
				? {
						kind: settings.clickEffect,
						progress: visual.clickProgress,
						color: normalizeClickEffectColor(settings.clickEffectColor),
						scale: settings.clickEffectScale,
						opacity: settings.clickEffectOpacity,
					}
				: null,
	};
}
