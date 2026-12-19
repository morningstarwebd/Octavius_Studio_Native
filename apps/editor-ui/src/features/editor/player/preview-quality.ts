/**
 * player/preview-quality.ts
 *
 * Adaptive preview-resolution policy for the Program Monitor.
 *
 * WHY THIS EXISTS
 * ---------------
 * The monitor's delivered frame size used to be `sequence × zoom × dpr` with
 * only a 3840px hard cap. In a COMPACT monitor the zoom is small and the
 * delivered frame is cheap; expanded, the zoom grows past 1.0 and the shell
 * was asked to render, read back, ship and upload a frame FAR larger than
 * the sequence has pixels (a 1280×720 sequence could demand a 3840×2160
 * transport frame — 33 MB per frame over IPC at 30 fps). That, not any
 * paint-side cost, was the expanded-mode lag.
 *
 * The policy caps the DELIVERED frame (the transport resolution Rust renders
 * into and streams over IPC) — never the sequence, the timeline frame rate,
 * or export quality. Compact and expanded modes ride the same canvas and the
 * same frame stream; only the requested transport size differs.
 *
 * MODES (device pixels, longest edge)
 * -----------------------------------
 *   Performance — 960px.  Decode/composite/readback/upload all stay cheap;
 *                         for machines under load or just monitoring playback.
 *   Balanced    — 1280px. The default: sharp for interaction, affordable to
 *                         composite and stream at 30/60 fps.
 *   Quality     — 1920px. Full 1080p-class delivery.
 *   Full        — no quality cap (the historical 3840px hard cap still
 *                 applies). Export-pixel-faithful delivery for inspection.
 *
 * Capacity: the Rust render governor additionally scales the INTERNAL raster
 * down under sustained load regardless of mode; it never upscales past the
 * transport size requested here. Changing modes never touches sequence
 * dimensions — export is unaffected by construction.
 */

export type PreviewQualityMode = "performance" | "balanced" | "quality" | "full";

/**
 * Authoritative rendering-profile spellings. These are the TypeScript mirrors
 * of `ner_protocol::rendering_profile::RenderingProfile`, including the same
 * canonical snake_case wire values. Rendering precision is deliberately kept
 * separate from the resolution caps above: a profile selects the working
 * format, while preview quality selects how many pixels are delivered.
 */
export type RenderingProfile = "rgba8_fast" | "rgba16_float_quality";

export const DEFAULT_RENDERING_PROFILE: RenderingProfile = "rgba8_fast";

export const RENDERING_PROFILES: ReadonlyArray<{
	id: RenderingProfile;
	label: string;
	title: string;
}> = [
	{
		id: "rgba8_fast",
		label: "8-bit fast",
		title:
			"RGBA8 sRGB, straight alpha. The default path: fastest and fully backward compatible.",
	},
	{
		id: "rgba16_float_quality",
		label: "16-bit float quality",
		title:
			"RGBA16F linear light, premultiplied alpha. Unsupported operations fail explicitly instead of downgrading.",
	},
];

/** Coerce untrusted persisted/wire values to a supported profile. */
export function coerceRenderingProfile(value: unknown): RenderingProfile {
	if (value === "rgba16_float_quality" || value === "rgba16_float" || value === "fp16") {
		return "rgba16_float_quality";
	}
	return DEFAULT_RENDERING_PROFILE;
}

/**
 * Premiere-style playback resolution: a literal fraction of the sequence
 * frame (Full / 1/2 / 1/4), independent of the absolute quality-mode cap
 * above. The delivered frame is capped by BOTH (the smaller cap wins).
 */
export type PlaybackResolution = "full" | "half" | "quarter";

export const PLAYBACK_RESOLUTION_FACTORS: Record<PlaybackResolution, number> = {
	full: 1,
	half: 0.5,
	quarter: 0.25,
};

/** Device-pixel longest-edge cap per mode. `null` = no quality cap. */
export const PREVIEW_QUALITY_CAPS: Record<PreviewQualityMode, number | null> = {
	performance: 960,
	balanced: 1280,
	quality: 1920,
	full: null,
};

export const PREVIEW_QUALITY_MODES: ReadonlyArray<{
	id: PreviewQualityMode;
	label: string;
	title: string;
}> = [
	{
		id: "performance",
		label: "Perf",
		title:
			"Performance — cap the delivered frame at 960px. Cheapest decode, composite and stream; for playback on loaded machines.",
	},
	{
		id: "balanced",
		label: "Balanced",
		title:
			"Balanced — cap the delivered frame at 1280px. Sharp interaction at 30/60 fps. Default.",
	},
	{
		id: "quality",
		label: "Quality",
		title:
			"Quality — cap the delivered frame at 1920px (1080p-class delivery).",
	},
	{
		id: "full",
		label: "Full",
		title:
			"Full resolution — no quality cap (3840px transport ceiling). Heaviest; for pixel-faithful inspection. Never changes export quality.",
	},
];

export const DEFAULT_PREVIEW_QUALITY: PreviewQualityMode = "balanced";

const STORAGE_KEY = "octavius.preview.quality";

function isMode(value: unknown): value is PreviewQualityMode {
	return (
		value === "performance" ||
		value === "balanced" ||
		value === "quality" ||
		value === "full"
	);
}

function readStored(): PreviewQualityMode {
	try {
		const raw =
			typeof window !== "undefined" ? window.localStorage.getItem(STORAGE_KEY) : null;
		return isMode(raw) ? raw : DEFAULT_PREVIEW_QUALITY;
	} catch {
		return DEFAULT_PREVIEW_QUALITY;
	}
}

let current: PreviewQualityMode = readStored();
const listeners = new Set<() => void>();

/** Current preview-quality mode. */
export function getPreviewQuality(): PreviewQualityMode {
	return current;
}

/** Persist and publish a new mode. No-op when unchanged. */
export function setPreviewQuality(mode: PreviewQualityMode): void {
	if (mode === current) return;
	current = mode;
	try {
		window.localStorage.setItem(STORAGE_KEY, mode);
	} catch {
		/* storage unavailable (private mode) — the in-memory choice still holds */
	}
	for (const listener of listeners) listener();
}

/** Subscribe to mode changes (for useSyncExternalStore). */
export function subscribePreviewQuality(listener: () => void): () => void {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
}

const RESOLUTION_STORAGE_KEY = "octavius.preview.resolution";

function isResolution(value: unknown): value is PlaybackResolution {
	return value === "full" || value === "half" || value === "quarter";
}

function readStoredResolution(): PlaybackResolution {
	try {
		const raw =
			typeof window !== "undefined" ? window.localStorage.getItem(RESOLUTION_STORAGE_KEY) : null;
		return isResolution(raw) ? raw : "full";
	} catch {
		return "full";
	}
}

let currentResolution: PlaybackResolution = readStoredResolution();

/** Current Premiere-style playback resolution fraction. */
export function getPlaybackResolution(): PlaybackResolution {
	return currentResolution;
}

/** Persist and publish a new playback resolution. No-op when unchanged. */
export function setPlaybackResolution(resolution: PlaybackResolution): void {
	if (resolution === currentResolution) return;
	currentResolution = resolution;
	try {
		window.localStorage.setItem(RESOLUTION_STORAGE_KEY, resolution);
	} catch {
		/* storage unavailable (private mode) — the in-memory choice still holds */
	}
	for (const listener of listeners) listener();
}

/** Subscribe to playback-resolution choices (mode listeners are notified too). */
export function subscribePlaybackResolution(listener: () => void): () => void {
	listeners.add(listener);
	return () => listeners.delete(listener);
}

/** Test seam: reset to the default without a window. */
export function resetPreviewQualityForTests(): void {
	current = DEFAULT_PREVIEW_QUALITY;
	currentResolution = "full";
	listeners.clear();
}

/**
 * Scale a viewport-need size down to the mode cap, preserving aspect ratio.
 * Sizes at or below the cap pass through untouched. Pure — used by the
 * surface before asking the shell to render.
 */
export function applyPreviewQualityCap(
	width: number,
	height: number,
	mode: PreviewQualityMode,
	sequenceLongestEdge?: number,
): { width: number; height: number } {
	const long = Math.max(width, height);
	if (!Number.isFinite(long) || long <= 0) {
		return { width: Math.max(1, Math.round(width) || 1), height: Math.max(1, Math.round(height) || 1) };
	}
	const modeCap = PREVIEW_QUALITY_CAPS[mode];
	const resolutionCap =
		sequenceLongestEdge && Number.isFinite(sequenceLongestEdge) && sequenceLongestEdge > 0
			? sequenceLongestEdge * PLAYBACK_RESOLUTION_FACTORS[currentResolution]
			: null;
	const cap =
		modeCap === null
			? resolutionCap
			: resolutionCap === null
				? modeCap
				: Math.min(modeCap, resolutionCap);
	if (cap === null || long <= cap) {
		return { width: Math.max(1, Math.round(width)), height: Math.max(1, Math.round(height)) };
	}
	const k = cap / long;
	return {
		width: Math.max(1, Math.round(width * k)),
		height: Math.max(1, Math.round(height * k)),
	};
}
