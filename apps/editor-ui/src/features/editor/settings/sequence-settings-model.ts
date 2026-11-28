/**
 * settings/sequence-settings-model.ts
 *
 * The single authoritative model for sequence FPS, canvas size and pixel aspect.
 *
 * FPS is stored as an exact rational (num/den) in `Sequence.timebase`, mirroring
 * `octavius-core::SequenceTimebase`. The legacy numeric `Sequence.fps` is kept as a
 * display/compatibility shadow and is derived from the rational on every write.
 * 23.976 and 29.97 are therefore never rounded to 24 or 30.
 *
 * Resolution, orientation and aspect presets are *views* of one canonical
 * width/height pair — there is no second source of truth.
 */

export interface Rational {
	num: number;
	den: number;
}

export interface SequenceSettingsValues {
	width: number;
	height: number;
	fps: Rational;
	pixelAspect: Rational;
}

export interface ResolutionPreset {
	label: string;
	width: number;
	height: number;
}

export interface AspectPreset {
	label: string;
	num: number;
	den: number;
}

export interface FrameRatePreset {
	label: string;
	fps: Rational;
}

export const MAX_CANVAS_SIDE = 16_384;
export const MAX_CANVAS_PIXELS = 33_177_600;
export const MAX_FPS = 1_000;
export const MAX_PAR_COMPONENT = 1_000;

export const RESOLUTION_PRESETS: readonly ResolutionPreset[] = [
	{ label: "1920 × 1080", width: 1920, height: 1080 },
	{ label: "1080 × 1920", width: 1080, height: 1920 },
	{ label: "1080 × 1080", width: 1080, height: 1080 },
	{ label: "2560 × 1440", width: 2560, height: 1440 },
	{ label: "3840 × 2160", width: 3840, height: 2160 },
] as const;

export const ASPECT_PRESETS: readonly AspectPreset[] = [
	{ label: "16:9", num: 16, den: 9 },
	{ label: "9:16", num: 9, den: 16 },
	{ label: "1:1", num: 1, den: 1 },
	{ label: "4:3", num: 4, den: 3 },
	{ label: "21:9", num: 21, den: 9 },
] as const;

/** Exact rates, identical to `octavius-core::timebase::derive_timebase_from_fps`. */
export const FRAME_RATE_PRESETS: readonly FrameRatePreset[] = [
	{ label: "23.976 fps", fps: { num: 24_000, den: 1_001 } },
	{ label: "24 fps", fps: { num: 24, den: 1 } },
	{ label: "25 fps", fps: { num: 25, den: 1 } },
	{ label: "29.97 fps", fps: { num: 30_000, den: 1_001 } },
	{ label: "30 fps", fps: { num: 30, den: 1 } },
	{ label: "50 fps", fps: { num: 50, den: 1 } },
	{ label: "59.94 fps", fps: { num: 60_000, den: 1_001 } },
	{ label: "60 fps", fps: { num: 60, den: 1 } },
] as const;

export const DEFAULT_SEQUENCE_SETTINGS: SequenceSettingsValues = {
	width: 1080,
	height: 1920,
	fps: { num: 30, den: 1 },
	pixelAspect: { num: 1, den: 1 },
};

function gcd(a: number, b: number): number {
	while (b !== 0) {
		const t = b;
		b = a % b;
		a = t;
	}
	return a === 0 ? 1 : a;
}

export function canonicalRational(num: number, den: number): Rational {
	const g = gcd(Math.abs(num), Math.abs(den)) || 1;
	return { num: Math.abs(num) / g, den: Math.abs(den) / g };
}

export function frameRateValue(fps: Rational): number {
	return fps.den === 0 ? Number.NaN : fps.num / fps.den;
}

/** Exact preset match first; otherwise a bounded-denominator approximation. */
export function rationalFromFpsInput(input: string): Rational | null {
	if (typeof input !== "string") return null;
	const trimmed = input.trim();
	if (!trimmed) return null;

	const slash = trimmed.match(/^(\d+(?:\.\d+)?)\s*\/\s*(\d+(?:\.\d+)?)$/);
	if (slash) {
		const n = Number(slash[1]);
		const d = Number(slash[2]);
		if (!Number.isFinite(n) || !Number.isFinite(d) || n <= 0 || d <= 0) return null;
		return canonicalRational(Math.round(n * 1_000), Math.round(d * 1_000));
	}
	if (!/^\d+(?:\.\d+)?$/.test(trimmed)) return null;
	const fps = Number(trimmed);
	if (!Number.isFinite(fps) || fps <= 0 || fps > MAX_FPS) return null;

	const preset = FRAME_RATE_PRESETS.find((p) => Math.abs(frameRateValue(p.fps) - fps) < 0.0005);
	if (preset) return { ...preset.fps };

	// Continued-fraction approximation, bounded so u32 storage cannot overflow.
	let remainder = fps;
	let pn = 1;
	let pd = 0;
	let qn = 0;
	let qd = 1;
	for (let i = 0; i < 12; i += 1) {
		const whole = Math.floor(remainder);
		const n = whole * pn + qn;
		const d = whole * pd + qd;
		if (n > 0 && d > 0 && n <= 0xffff_ffff && d <= 0xffff_ffff) {
			qn = pn;
			qd = pd;
			pn = n;
			pd = d;
		}
		const frac = remainder - whole;
		if (frac < 1e-9) break;
		remainder = 1 / frac;
	}
	const result = canonicalRational(pn, pd);
	return Math.abs(frameRateValue(result) - fps) < 0.0005 ? result : null;
}

export function formatFrameRate(fps: Rational): string {
	const value = frameRateValue(fps);
	if (!Number.isFinite(value)) return "—";
	const preset = FRAME_RATE_PRESETS.find((p) => p.fps.num === fps.num && p.fps.den === fps.den);
	if (preset) return preset.label.replace(" fps", "");
	return Number(value.toFixed(3)).toString();
}

export function formatPixelAspect(par: Rational): string {
	return `${canonicalRational(par.num, par.den).num}:${canonicalRational(par.num, par.den).den}`;
}

export function dimensionsForAspect(width: number, aspect: Rational): { width: number; height: number } {
	if (aspect.den === 0 || aspect.num <= 0 || !Number.isFinite(width)) {
		return { width, height: width };
	}
	const height = Math.round((width * aspect.den) / aspect.num);
	return { width, height };
}

export function aspectLabel(width: number, height: number): string {
	if (height === 0) return "Custom";
	const match = ASPECT_PRESETS.find((a) => Math.abs(width / height - a.num / a.den) < 0.001);
	return match ? match.label : "Custom";
}

export function orientationLabel(width: number, height: number): "Landscape" | "Portrait" | "Square" {
	if (width > height) return "Landscape";
	if (width < height) return "Portrait";
	return "Square";
}

export function validateSequenceSettings(values: SequenceSettingsValues): string[] {
	const errors: string[] = [];
	const { width, height, fps, pixelAspect } = values;

	if (!Number.isInteger(width) || width <= 0) errors.push("Width must be a positive whole number of pixels.");
	if (!Number.isInteger(height) || height <= 0) errors.push("Height must be a positive whole number of pixels.");
	if (Number.isInteger(width) && Number.isInteger(height) && width > 0 && height > 0) {
		if (width > MAX_CANVAS_SIDE || height > MAX_CANVAS_SIDE) {
			errors.push(`Each side must be at most ${MAX_CANVAS_SIDE.toLocaleString()} pixels.`);
		}
		if (width * height > MAX_CANVAS_PIXELS) {
			errors.push(`Canvas area must not exceed ${MAX_CANVAS_PIXELS.toLocaleString()} pixels.`);
		}
	}

	if (!Number.isInteger(fps.num) || !Number.isInteger(fps.den) || fps.num <= 0 || fps.den <= 0) {
		errors.push("Frame rate must have positive whole-number numerator and denominator.");
	} else {
		if (fps.num > 0xffff_ffff || fps.den > 0xffff_ffff) {
			errors.push("Frame rate components are too large for the engine.");
		}
		const value = frameRateValue(fps);
		if (!Number.isFinite(value) || value <= 0) errors.push("Frame rate must be a finite positive number.");
		else if (value > MAX_FPS) errors.push(`Frame rate must not exceed ${MAX_FPS} fps.`);
	}

	if (
		!Number.isInteger(pixelAspect.num) ||
		!Number.isInteger(pixelAspect.den) ||
		pixelAspect.num <= 0 ||
		pixelAspect.den <= 0 ||
		pixelAspect.num > MAX_PAR_COMPONENT ||
		pixelAspect.den > MAX_PAR_COMPONENT
	) {
		errors.push("Pixel aspect ratio must use positive whole numbers no greater than 1,000.");
	}

	return errors;
}
