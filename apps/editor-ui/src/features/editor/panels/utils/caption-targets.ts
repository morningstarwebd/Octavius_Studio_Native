/**
 * caption-targets.ts
 *
 * Single owner of "which caption clips does this panel edit?" for the
 * Subtitle tab (Edit / Animations / Presets) and the Text panel.
 *
 * Semantics (TXT-001):
 *   - An explicit selection of caption clips is the edit target.
 *   - With no explicit caption selection, the single active caption
 *     (if any) is the target.
 *   - With neither, there is NO target. Panels must show their empty
 *     state and must never fall back to "all captions in the project" —
 *     that fallback silently restyled every caption when the user moved
 *     one slider with nothing selected.
 *
 * Display rule: panels show the FIRST target's values. Whenever more
 * than one target exists that must be stated on screen (see
 * captionScopeLabel), never presented as if it were every target's value.
 */

export type CaptionTargetSource = "selection" | "active" | "none";

export interface CaptionTargetResolution {
	clipIds: string[];
	source: CaptionTargetSource;
}

export interface CaptionTargetInput {
	selection: readonly string[];
	activeClipId: string | null;
	isCaption: (clipId: string) => boolean;
}

/**
 * Resolve the caption clips a panel may read from and write to.
 * Selection wins; a lone active caption is the fallback; otherwise none.
 * IDs are de-duplicated, preserving selection order.
 */
export function resolveCaptionTargets(
	input: CaptionTargetInput,
): CaptionTargetResolution {
	const seen = new Set<string>();
	const selected: string[] = [];
	for (const id of input.selection) {
		if (!seen.has(id) && input.isCaption(id)) {
			seen.add(id);
			selected.push(id);
		}
	}
	if (selected.length > 0) {
		return { clipIds: selected, source: "selection" };
	}
	if (input.activeClipId && input.isCaption(input.activeClipId)) {
		return { clipIds: [input.activeClipId], source: "active" };
	}
	return { clipIds: [], source: "none" };
}

/**
 * Human-readable edit-scope statement for panel headers.
 * Returns null for a single target (nothing to disambiguate).
 */
export function captionScopeLabel(
	clipIds: readonly string[],
): string | null {
	if (clipIds.length <= 1) return null;
	return `Showing first of ${clipIds.length} selected — edits apply to all ${clipIds.length}`;
}

/**
 * True when the given detail keys are not identical across every target
 * clip. Used to flag "values differ across selection" instead of silently
 * presenting the first clip's values as universal (Premiere shows a dash
 * for this case; panels that cannot render a dash must at least say so).
 */
export function hasMixedValues(
	detailsByClipId: Readonly<Record<string, Record<string, unknown> | undefined>>,
	clipIds: readonly string[],
	keys: readonly string[],
): boolean {
	if (clipIds.length <= 1) return false;
	for (const key of keys) {
		const first = JSON.stringify(detailsByClipId[clipIds[0]]?.[key]);
		for (const id of clipIds.slice(1)) {
			if (JSON.stringify(detailsByClipId[id]?.[key]) !== first) return true;
		}
	}
	return false;
}
