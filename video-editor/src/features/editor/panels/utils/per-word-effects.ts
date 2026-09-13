/**
 * per-word-effects.ts
 *
 * Pure helpers for the per-word text effects stored on caption clips.
 *
 * The codebase has accumulated three historical representations of a
 * per-word effect (shadow / glow / stroke / outline) inside the
 * `wordShadows` / `wordGlows` / `wordStrokes` / `wordOutlines` maps:
 *
 *   A) panel/object form:  { enabled, layers: [...] }
 *   B) player form:        [ { enabled, ... }, ... ]
 *   C) legacy layer form:  { enabled, ... }
 *
 * The player renderer expects form B (an array of layers). These helpers
 * normalize between the forms without breaking data already stored in
 * existing projects.
 */

export const normalizeEffectLayers = (val: unknown): any[] => {
	if (Array.isArray(val)) return val;
	if (val && Array.isArray((val as any).layers)) return (val as any).layers;
	if (val) return [val];
	return [];
};

/**
 * Resolve a per-word effect for a single word index into a normalized
 * `{ enabled, layers }` object. Returns `undefined` when the word has no
 * entry so callers can fall back to the global effect.
 */
export const resolvePerWordEffect = (
	map: Record<number, unknown> | undefined,
	wordIndex: number,
): { enabled: boolean; layers: any[] } | undefined => {
	const val = map?.[wordIndex];
	if (val === undefined) return undefined;

	const layers = normalizeEffectLayers(val);
	const enabled =
		layers.length > 0 &&
		layers.some((l) => l?.enabled !== false);

	return { enabled, layers };
};

/**
 * Apply the master on/off flag to a list of layers. The player renderer
 * has no master flag (it only inspects `layer.enabled`), so "off" is
 * represented by disabling every layer. Returns a new array and never
 * mutates the input.
 */
export const applyEffectMaster = (
	layers: any[],
	enabled: boolean,
): any[] =>
	enabled
		? layers
		: layers.map((l) => ({ ...l, enabled: false }));

/**
 * Merge a partial effects patch into the current effects object without
 * dropping any effect that was not part of the patch.
 */
export const mergeEffects = (
	current: unknown,
	patch: unknown,
): Record<string, any> =>
	({ ...(current ?? {}), ...(patch ?? {}) });
