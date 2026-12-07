/**
 * Pure planner for applying a caption preset without destroying clip identity.
 *
 * The legacy path always deleted every caption and re-added transformed
 * copies. When the transformation did not actually change the word grouping,
 * that was a destructive no-op. This planner detects that case: if every
 * transformed caption corresponds one-to-one (by identical word text/timing)
 * to a distinct original, the preset is a pure restyle and is applied in place.
 */

export interface PresetCandidate {
  id: string;
  details: Record<string, any>;
}

export type PresetApplyPlan =
  | { kind: "in-place"; patches: Array<{ id: string; details: Record<string, any> }> }
  | { kind: "restructure" };

/** Identity of a caption's word group: text plus timing, order-sensitive. */
function groupKey(caption: PresetCandidate): string {
  const words = Array.isArray(caption.details?.words) ? caption.details.words : [];
  return words
    .map((w: any) => `${String(w?.word ?? "")}|${Number(w?.start)}|${Number(w?.end)}`)
    .join(";");
}

export function planPresetApplication(
  originals: readonly PresetCandidate[],
  transformed: readonly PresetCandidate[],
  presetDetails: Record<string, any>,
): PresetApplyPlan {
  if (originals.length === 0 || originals.length !== transformed.length) {
    return { kind: "restructure" };
  }
  const byKey = new Map<string, PresetCandidate>();
  for (const original of originals) {
    const key = groupKey(original);
    // Duplicate groups are ambiguous: never guess which original owns a style.
    if (byKey.has(key)) return { kind: "restructure" };
    byKey.set(key, original);
  }
  const claimed = new Set<string>();
  const patches: Array<{ id: string; details: Record<string, any> }> = [];
  for (const next of transformed) {
    const original = byKey.get(groupKey(next));
    if (!original || claimed.has(original.id)) return { kind: "restructure" };
    claimed.add(original.id);
    patches.push({ id: original.id, details: presetDetails });
  }
  return { kind: "in-place", patches };
}
