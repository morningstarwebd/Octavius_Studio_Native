/**
 * Resolution-independent scene effect metrics.
 *
 * The editor preview and the export renderer work at very different pixel
 * sizes. Effect settings are authored against a 640px reference width so both
 * compositors produce the same look at any resolution.
 */

export const EFFECT_REFERENCE_WIDTH = 640;

export interface SceneEffectMetrics {
	viewportScale: number;
	backgroundBlurPx: number;
	backgroundOverscanPx: number;
	shadowFilter: string;
	/** Structured form for renderers that cannot use CSS filter strings. */
	shadows: SceneShadow[];
}

export interface SceneShadow {
	offsetY: number;
	blur: number;
	alpha: number;
}

const SHADOW_LAYERS: Array<{ offsetY: number; blur: number; alpha: number }> = [
	{ offsetY: 12, blur: 48, alpha: 0.7 },
	{ offsetY: 4, blur: 16, alpha: 0.5 },
	{ offsetY: 2, blur: 8, alpha: 0.3 },
];

function nonNegative(value: number): number {
	return Number.isFinite(value) ? Math.max(0, value) : 0;
}

function formatAlpha(value: number): string {
	// Three decimals keeps the CSS string stable across JS engines.
	return String(Math.round(value * 1000) / 1000);
}

export function getSceneEffectMetrics(input: {
	viewportWidth: number;
	backgroundBlur: number;
	shadowIntensity: number;
}): SceneEffectMetrics {
	const scale =
		Math.max(1, nonNegative(input.viewportWidth)) / EFFECT_REFERENCE_WIDTH;
	const blurPx = nonNegative(input.backgroundBlur) * scale;
	const intensity = nonNegative(input.shadowIntensity);

	const shadows: SceneShadow[] = SHADOW_LAYERS.map((layer) => ({
		offsetY: layer.offsetY * intensity * scale,
		blur: layer.blur * intensity * scale,
		alpha: layer.alpha * intensity,
	}));

	return {
		viewportScale: scale,
		backgroundBlurPx: blurPx,
		backgroundOverscanPx: Math.ceil(blurPx * 2),
		shadowFilter:
			intensity > 0
				? shadows
						.map(
							(shadow) =>
								`drop-shadow(0 ${shadow.offsetY}px ${shadow.blur}px rgba(0,0,0,${formatAlpha(shadow.alpha)}))`,
						)
						.join(" ")
				: "none",
		shadows: intensity > 0 ? shadows : [],
	};
}
