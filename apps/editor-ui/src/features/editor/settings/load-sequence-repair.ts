/**
 * settings/load-sequence-repair.ts
 *
 * Batch 4 (D6 + D10) load policy for sequence settings — the TypeScript
 * half. The Rust mirror lives in `octavius-format` (decode-time raw-JSON
 * normalization); both implement the SAME table:
 *
 * Canvas (repaired as one coherent pair):
 *   - valid pair (positive integers, side ≤ 16,384, area ≤ 33,177,600)
 *     preserved verbatim (landscape/square/custom untouched);
 *   - missing or invalid in any part → canonical portrait fallback
 *     1080×1920, recorded in the repair ledger.
 *
 * FPS / timebase (fps float ↔ exact rational pair):
 *   - both valid and consistent (|fps − num/den| ≤ 0.0005, the P0 preset
 *     tolerance) → preserved; a non-canonical pair is gcd-reduced and
 *     the reduction is ledgered;
 *   - fps valid, timebase invalid/missing → timebase derived from fps
 *     (preset snap, else continued fraction / millihertz — canonicalized);
 *   - timebase valid, fps invalid/missing → fps derived as num/den;
 *   - both invalid → load REJECTED with a precise error (never a silent
 *     30/1 substitution);
 *   - both valid but contradictory → load REJECTED (do not guess).
 *
 * Pixel aspect: absent means square (unchanged); a valid pair is
 * gcd-canonicalized; any other present value is invalid and repaired to
 * square 1:1, ledgered.
 *
 * Every repair records { sequenceId, field, original, repaired, reason }
 * so the caller can surface a load notice; nothing is masked silently.
 * Duration is NOT handled here — the D5 grow-only normalization stays a
 * separate, documented step in the reducer / Rust decode.
 */

import type { Project } from "../engine/engine-core/types";
import {
	MAX_CANVAS_PIXELS,
	MAX_CANVAS_SIDE,
	MAX_FPS,
	MAX_PAR_COMPONENT,
	DEFAULT_SEQUENCE_SETTINGS,
	canonicalRational,
	rationalFromFpsInput,
	type Rational,
} from "./sequence-settings-model";

/** Absolute fps↔timebase consistency tolerance (P0 preset-snap bound). */
export const FPS_CONSISTENCY_TOLERANCE = 0.0005;

export interface LoadRepair {
	sequenceId: string;
	field: string;
	original: string;
	repaired: string;
	reason: string;
}

export type NormalizeOnLoadResult =
	| { project: Project; repairs: LoadRepair[] }
	| { error: string };

function repr(value: unknown): string {
	if (value === undefined) return "missing";
	if (typeof value === "number" && !Number.isFinite(value)) return String(value);
	try {
		const text = JSON.stringify(value);
		return text === undefined ? "missing" : text;
	} catch {
		return String(value);
	}
}

function intValue(value: unknown): number | null {
	return typeof value === "number" && Number.isFinite(value) && Number.isInteger(value)
		? value
		: null;
}

/** A canvas pair is valid only as a whole: positive ints within P0 bounds. */
export function validCanvasPair(canvas: unknown): { width: number; height: number } | null {
	if (!canvas || typeof canvas !== "object") return null;
	const width = intValue((canvas as { width?: unknown }).width);
	const height = intValue((canvas as { height?: unknown }).height);
	if (width === null || height === null || width <= 0 || height <= 0) return null;
	if (width > MAX_CANVAS_SIDE || height > MAX_CANVAS_SIDE) return null;
	if (width * height > MAX_CANVAS_PIXELS) return null;
	return { width, height };
}

/** Valid persisted fps: finite, > 0, ≤ MAX_FPS. Anything else is invalid. */
export function validFps(fps: unknown): number | null {
	return typeof fps === "number" && Number.isFinite(fps) && fps > 0 && fps <= MAX_FPS
		? fps
		: null;
}

export interface ValidTimebase {
	raw: Rational;
	canonical: Rational;
	value: number;
}

/** Valid persisted timebase: positive int pair whose value is ≤ MAX_FPS. */
export function validTimebase(timebase: unknown): ValidTimebase | null {
	if (!timebase || typeof timebase !== "object") return null;
	const num = intValue((timebase as { num?: unknown }).num);
	const den = intValue((timebase as { den?: unknown }).den);
	if (num === null || den === null || num <= 0 || den <= 0) return null;
	if (num > 0xffff_ffff || den > 0xffff_ffff) return null;
	const value = num / den;
	if (!Number.isFinite(value) || value <= 0 || value > MAX_FPS) return null;
	return { raw: { num, den }, canonical: canonicalRational(num, den), value };
}

/**
 * Derive the canonical timebase for a VALID fps: preset snap first
 * (23.976 → 24000/1001), else continued fraction, else exact millihertz.
 * Mirrors Rust `FrameRate::from_f64` for fps values that pass `validFps`.
 */
export function deriveTimebaseFromFps(fps: number): Rational {
	const derived = rationalFromFpsInput(String(fps));
	if (derived) return derived;
	return canonicalRational(Math.round(fps * 1000), 1000);
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function normalizeSequenceSettingsOnLoad(project: Project): NormalizeOnLoadResult {
	const sequences = (project as { sequences?: unknown }).sequences;
	if (!isPlainObject(sequences)) {
		// No sequence map to repair — downstream leniency/serde owns this
		// shape; the settings policy has nothing to act on.
		return { project, repairs: [] };
	}

	const repairs: LoadRepair[] = [];
	let nextSequences: Record<string, unknown> | null = null;

	for (const sequenceId of Object.keys(sequences).sort()) {
		const rawSeq = sequences[sequenceId];
		if (!isPlainObject(rawSeq)) {
			return {
				error: `Sequence "${sequenceId}": entry is not an object (${repr(rawSeq)}); load refused.`,
			};
		}
		const seq: Record<string, unknown> = { ...rawSeq };
		let changed = false;

		// ── Canvas: one coherent pair ──────────────────────────────────────
		if (!validCanvasPair(seq.canvas)) {
			repairs.push({
				sequenceId,
				field: "canvas",
				original: repr(seq.canvas),
				repaired: `${DEFAULT_SEQUENCE_SETTINGS.width}×${DEFAULT_SEQUENCE_SETTINGS.height}`,
				reason: "canvas missing or invalid; replaced as a pair with the canonical portrait fallback",
			});
			seq.canvas = {
				width: DEFAULT_SEQUENCE_SETTINGS.width,
				height: DEFAULT_SEQUENCE_SETTINGS.height,
			};
			changed = true;
		}

		// ── FPS ↔ timebase ─────────────────────────────────────────────────
		const fps = validFps(seq.fps);
		const timebase = validTimebase(seq.timebase);
		if (fps !== null && timebase !== null) {
			if (Math.abs(fps - timebase.value) > FPS_CONSISTENCY_TOLERANCE) {
				return {
					error:
						`Sequence "${sequenceId}": fps ${fps} contradicts timebase ` +
						`${timebase.raw.num}/${timebase.raw.den} (${timebase.value}); load refused — ` +
						`refusing to guess which rate is authoritative.`,
				};
			}
			if (
				timebase.canonical.num !== timebase.raw.num ||
				timebase.canonical.den !== timebase.raw.den
			) {
				repairs.push({
					sequenceId,
					field: "timebase",
					original: repr(timebase.raw),
					repaired: `${timebase.canonical.num}/${timebase.canonical.den}`,
					reason: "canonicalized to lowest terms",
				});
				seq.timebase = timebase.canonical;
				changed = true;
			}
		} else if (fps !== null) {
			const derived = deriveTimebaseFromFps(fps);
			repairs.push({
				sequenceId,
				field: "timebase",
				original: repr(seq.timebase),
				repaired: `${derived.num}/${derived.den}`,
				reason:
					seq.timebase === undefined
						? "timebase missing; derived from fps"
						: "timebase invalid; derived from fps",
			});
			seq.timebase = derived;
			changed = true;
		} else if (timebase !== null) {
			repairs.push({
				sequenceId,
				field: "fps",
				original: repr(seq.fps),
				repaired: String(timebase.value),
				reason: "fps invalid or missing; derived from timebase",
			});
			seq.fps = timebase.value;
			changed = true;
			if (
				timebase.canonical.num !== timebase.raw.num ||
				timebase.canonical.den !== timebase.raw.den
			) {
				repairs.push({
					sequenceId,
					field: "timebase",
					original: repr(timebase.raw),
					repaired: `${timebase.canonical.num}/${timebase.canonical.den}`,
					reason: "canonicalized to lowest terms",
				});
				seq.timebase = timebase.canonical;
			}
		} else {
			return {
				error:
					`Sequence "${sequenceId}": both fps (${repr(seq.fps)}) and timebase ` +
					`(${repr(seq.timebase)}) are invalid or missing; load refused — ` +
					`no silent default rate substituted.`,
			};
		}

		// ── Pixel aspect (absent = square, untouched) ──────────────────────
		const par = seq.pixelAspect;
		if (par !== undefined && par !== null) {
			const num = isPlainObject(par) ? intValue(par.num) : null;
			const den = isPlainObject(par) ? intValue(par.den) : null;
			if (
				num === null ||
				den === null ||
				num <= 0 ||
				den <= 0 ||
				num > MAX_PAR_COMPONENT ||
				den > MAX_PAR_COMPONENT
			) {
				repairs.push({
					sequenceId,
					field: "pixelAspect",
					original: repr(par),
					repaired: "1:1",
					reason: "pixel aspect invalid; replaced with square pixels",
				});
				seq.pixelAspect = { num: 1, den: 1 };
				changed = true;
			} else {
				const canonical = canonicalRational(num, den);
				if (canonical.num !== num || canonical.den !== den) {
					repairs.push({
						sequenceId,
						field: "pixelAspect",
						original: repr(par),
						repaired: `${canonical.num}:${canonical.den}`,
						reason: "canonicalized to lowest terms",
					});
					seq.pixelAspect = canonical;
					changed = true;
				}
			}
		}

		if (changed) {
			if (nextSequences === null) nextSequences = { ...sequences };
			nextSequences[sequenceId] = seq;
		}
	}

	if (nextSequences === null) return { project, repairs: [] };
	return {
		project: { ...project, sequences: nextSequences } as Project,
		repairs,
	};
}

/** One-line, user-facing rendering of a repair ledger for a load notice. */
export function formatLoadRepairs(repairs: readonly LoadRepair[]): string {
	return repairs
		.map((r) => `sequence ${r.sequenceId} ${r.field}: ${r.original} → ${r.repaired} (${r.reason})`)
		.join("; ");
}
