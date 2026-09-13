/**
 * effect-apply-target.ts — single source of truth for "which clip does an
 * applied effect land on".
 *
 * Before this helper, every apply path used `selection[0]` (the first selected
 * clip). After a video+audio import the clips are linked and BOTH selected
 * (`[video, audio]`), so `selection[0]` was the VIDEO clip — audio effects were
 * silently stored on the video clip and the Effect Control Panel faithfully
 * showed the (wrong) video clip's effects.
 *
 * The semantic rule is now centralized:
 *
 *   Effects target the clip type they are designed for.
 *
 * Priority:
 *   1. Preferred-type clip in the current selection.
 *   2. Preferred-type clip at the interaction / playhead point.
 *   3. First selected clip (prefer-but-allow: apply to whatever is selected).
 *   4. The interaction / playhead clip itself (prefer-but-allow fallback).
 *   5. null — nothing to target.
 *
 * `preferredType` of `null` disables type preference (legacy fallback to the
 * first selected / interaction clip, exactly as before).
 *
 * This is consumed by the Effects panel (video sub-tab), the Audio sub-tab,
 * and the timeline drag/drop — so the rule cannot drift between entry points.
 * It does NOT modify the audio engine, compiler, preview mixer, or renderer;
 * it only decides the destination clip id.
 */
export interface ClipLike {
  id: string;
  type: string;
}

export type PreferredClipType = "audio" | "video" | null;

export interface PickApplyTargetOptions {
  selectionIds: string[];
  allClips: Record<string, ClipLike | undefined> | ClipLike[];
  interactionClip?: ClipLike | null;
  preferredType: PreferredClipType;
}

export function pickApplyTargetClip(opts: PickApplyTargetOptions): string | null {
  const { selectionIds, preferredType } = opts;
  const clipsArr = Array.isArray(opts.allClips)
    ? opts.allClips
    : (Object.values(opts.allClips).filter(Boolean) as ClipLike[]);
  const byId = (id: string) => clipsArr.find((c) => c.id === id);
  const interaction = opts.interactionClip ?? null;

  const selectedClips = selectionIds
    .map((id) => byId(id))
    .filter((c): c is ClipLike => !!c);

  if (preferredType) {
    // 1. Preferred-type clip in the current selection.
    const inSelection = selectedClips.find((c) => c.type === preferredType);
    if (inSelection) return inSelection.id;
    // 2. Preferred-type clip at the interaction / playhead point.
    if (interaction && interaction.type === preferredType) return interaction.id;
  }

  // 3. First selected clip (prefer-but-allow: apply to whatever is selected).
  if (selectedClips.length > 0) return selectedClips[0].id;

  // 4. The interaction / playhead clip itself (prefer-but-allow fallback).
  if (interaction) return interaction.id;

  // 5. Nothing to target.
  return null;
}
