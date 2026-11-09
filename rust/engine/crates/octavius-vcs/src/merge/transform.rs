//! Clip transform three-way merge conforming to §C5, §7.4, and §I14.
//!
//! Native domain merge for `Clip.transform` (position, scale, rotation, opacity,
//! flips, anchors). Every field is merged independently with the shared
//! base-relative scalar rule: identical edits merge cleanly, independent edits
//! from both sides are preserved, and divergent same-property edits emit an
//! explicit `ScalarDivergence` conflict. No field is silently defaulted to ours.

use octavius_core::model::Transform;

use super::conflict::MergeConflict;
use super::entity::merge_scalar;

/// Merges the top-level `Clip.label` and `Clip.link_group_id` scalar fields
/// (they are model fields on `Clip`, not keys inside `details`).
pub fn merge_clip_scalar_overlay(
    clip_id: &str,
    base: Option<&octavius_core::model::Clip>,
    ours: &octavius_core::model::Clip,
    theirs: &octavius_core::model::Clip,
    conflicts: &mut Vec<MergeConflict>,
) -> (Option<String>, Option<String>) {
    let label = merge_scalar(
        "clip.label",
        "clip",
        clip_id,
        base.map(|b| &b.label),
        &ours.label,
        &theirs.label,
        conflicts,
    );
    let link_group_id = merge_scalar(
        "clip.link_group_id",
        "clip",
        clip_id,
        base.map(|b| &b.link_group_id),
        &ours.link_group_id,
        &theirs.link_group_id,
        conflicts,
    );
    (label, link_group_id)
}

/// Merges a clip `Transform` field-by-field. `base = None` means the clip was
/// added on both sides concurrently; divergent fields then conflict explicitly.
pub fn merge_transform(
    clip_id: &str,
    base: Option<&Transform>,
    ours: &Transform,
    theirs: &Transform,
    conflicts: &mut Vec<MergeConflict>,
) -> Transform {
    Transform {
        x: merge_scalar(
            "clip.transform.position.x", "clip", clip_id,
            base.map(|b| &b.x), &ours.x, &theirs.x, conflicts,
        ),
        y: merge_scalar(
            "clip.transform.position.y", "clip", clip_id,
            base.map(|b| &b.y), &ours.y, &theirs.y, conflicts,
        ),
        scale_x: merge_scalar(
            "clip.transform.scale.x", "clip", clip_id,
            base.map(|b| &b.scale_x), &ours.scale_x, &theirs.scale_x, conflicts,
        ),
        scale_y: merge_scalar(
            "clip.transform.scale.y", "clip", clip_id,
            base.map(|b| &b.scale_y), &ours.scale_y, &theirs.scale_y, conflicts,
        ),
        rotate: merge_scalar(
            "clip.transform.rotation", "clip", clip_id,
            base.map(|b| &b.rotate), &ours.rotate, &theirs.rotate, conflicts,
        ),
        opacity: merge_scalar(
            "clip.transform.opacity", "clip", clip_id,
            base.map(|b| &b.opacity), &ours.opacity, &theirs.opacity, conflicts,
        ),
        flip_x: merge_scalar(
            "clip.transform.flip_x", "clip", clip_id,
            base.map(|b| &b.flip_x), &ours.flip_x, &theirs.flip_x, conflicts,
        ),
        flip_y: merge_scalar(
            "clip.transform.flip_y", "clip", clip_id,
            base.map(|b| &b.flip_y), &ours.flip_y, &theirs.flip_y, conflicts,
        ),
        anchor_x: merge_scalar(
            "clip.transform.anchor_x", "clip", clip_id,
            base.map(|b| &b.anchor_x), &ours.anchor_x, &theirs.anchor_x, conflicts,
        ),
        anchor_y: merge_scalar(
            "clip.transform.anchor_y", "clip", clip_id,
            base.map(|b| &b.anchor_y), &ours.anchor_y, &theirs.anchor_y, conflicts,
        ),
    }
}
