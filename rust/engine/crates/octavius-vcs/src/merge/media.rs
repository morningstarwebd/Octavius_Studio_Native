//! Typed three-way merge for `Project.media_assets` (Phase 3, Item 12).
//!
//! Membership merges by presence on `id` (the stable media identity — the
//! asset's durability anchor); independent metadata edits on both branches
//! merge cleanly; divergent edits at a shared field or sub-key raise typed
//! conflicts at `media_asset.<field>` (ours kept; publication blocked).
//! `probe` and `provenance` merge through the field-level presence matrix
//! (same granularity as `project.global_grading.params`).
//!
//! Output ordering is deterministic: the merged vec is sorted by asset id
//! (canonical array order — content-hash identity requires it). Conflicts
//! carry `media_asset.<field>` paths. `clip.asset_id` is never read here.

use octavius_core::model::MediaAsset;
use std::collections::HashMap;

use super::conflict::MergeConflict;
use super::entity::merge_scalar;
use super::json_object::merge_optional_json_bag;
use super::presence::{self, MembershipMergeResult};

pub fn merge_media_assets(
    base: &[MediaAsset],
    ours: &[MediaAsset],
    theirs: &[MediaAsset],
    conflicts: &mut Vec<MergeConflict>,
) -> Vec<MediaAsset> {
    let map = |v: &[MediaAsset]| -> HashMap<String, MediaAsset> {
        v.iter().map(|a| (a.id.clone(), a.clone())).collect()
    };
    let b = map(base);
    let o = map(ours);
    let t = map(theirs);

    let MembershipMergeResult { entities, conflicts: mem_conflicts, .. } = presence::merge_membership(
        &b, &o, &t, "media_asset",
        |a: &MediaAsset, b: &MediaAsset| a == b,
        merge_asset_fields,
    );
    conflicts.extend(mem_conflicts);

    let mut vec: Vec<MediaAsset> = entities.into_values().collect();
    vec.sort_by(|a, b| a.id.cmp(&b.id));
    vec
}

fn merge_asset_fields(
    id: &str,
    b_opt: Option<&MediaAsset>,
    o: &MediaAsset,
    t: &MediaAsset,
) -> (MediaAsset, Vec<MergeConflict>) {
    let mut sub_conflicts = Vec::new();
    let mut m = o.clone();

    macro_rules! field {
        ($path:expr, $name:ident) => {
            m.$name = merge_scalar($path, "media_asset", id, b_opt.map(|x| &x.$name), &o.$name, &t.$name, &mut sub_conflicts);
        };
    }
    field!("media_asset.name", name);
    field!("media_asset.kind", kind);
    field!("media_asset.duration", duration);
    field!("media_asset.width", width);
    field!("media_asset.height", height);
    field!("media_asset.fps", fps);
    field!("media_asset.persist_status", persist_status);
    field!("media_asset.asset_ref", asset_ref);
    field!("media_asset.decode_strategy", decode_strategy);
    field!("media_asset.native_path", native_path);
    field!("media_asset.source_url", source_url);
    // F3 step 2: persisted storage identity merges as scalars. Divergent
    // edits (e.g. managed vs linked on two branches) conflict explicitly —
    // modes are never silently coerced.
    field!("media_asset.storage_mode", storage_mode);
    field!("media_asset.content_hash", content_hash);
    field!("media_asset.size_bytes", size_bytes);

    m.probe = merge_optional_json_bag(
        "media_asset.probe", "media_asset", id,
        b_opt.and_then(|x| x.probe.clone()), o.probe.clone(), t.probe.clone(), &mut sub_conflicts,
    );
    m.provenance = merge_opt_provenance(
        "media_asset.provenance", id,
        b_opt.and_then(|x| x.provenance.clone()), &o.provenance, &t.provenance, &mut sub_conflicts,
    );
    m.source_review = merge_opt_source_review(
        "media_asset.source_review", id,
        b_opt.and_then(|x| x.source_review.clone()), &o.source_review, &t.source_review, &mut sub_conflicts,
    );
    (m, sub_conflicts)
}

fn merge_opt_provenance(
    path: &str,
    id: &str,
    base: Option<octavius_core::model::AssetProvenance>,
    ours: &Option<octavius_core::model::AssetProvenance>,
    theirs: &Option<octavius_core::model::AssetProvenance>,
    conflicts: &mut Vec<MergeConflict>,
) -> Option<octavius_core::model::AssetProvenance> {
    let b_v = base.and_then(|p| serde_json::to_value(p).ok());
    let o_v = ours.as_ref().and_then(|p| serde_json::to_value(p).ok());
    let t_v = theirs.as_ref().and_then(|p| serde_json::to_value(p).ok());
    match merge_optional_json_bag(path, "media_asset", id, b_v, o_v, t_v, conflicts) {
        Some(v) => match serde_json::from_value::<octavius_core::model::AssetProvenance>(v) {
            Ok(p) => Some(p),
            Err(e) => {
                conflicts.push(super::conflict::MergeConflict::new(
                    path, "media_asset", id, super::conflict::ConflictKind::ScalarDivergence,
                    super::conflict::ConflictSide::Both, 1,
                    format!("merged provenance failed to deserialize ({}); ours kept", e),
                ));
                ours.clone()
            }
        },
        None => None,
    }
}

fn merge_opt_source_review(
    path: &str,
    id: &str,
    base: Option<octavius_core::model::SourceReview>,
    ours: &Option<octavius_core::model::SourceReview>,
    theirs: &Option<octavius_core::model::SourceReview>,
    conflicts: &mut Vec<MergeConflict>,
) -> Option<octavius_core::model::SourceReview> {
    let b_v = base.and_then(|p| serde_json::to_value(p).ok());
    let o_v = ours.as_ref().and_then(|p| serde_json::to_value(p).ok());
    let t_v = theirs.as_ref().and_then(|p| serde_json::to_value(p).ok());
    match merge_optional_json_bag(path, "media_asset", id, b_v, o_v, t_v, conflicts) {
        Some(v) => match serde_json::from_value::<octavius_core::model::SourceReview>(v) {
            Ok(p) => Some(p),
            Err(e) => {
                conflicts.push(super::conflict::MergeConflict::new(
                    path, "media_asset", id, super::conflict::ConflictKind::ScalarDivergence,
                    super::conflict::ConflictSide::Both, 1,
                    format!("merged source review failed to deserialize ({}); ours kept", e),
                ));
                ours.clone()
            }
        },
        None => None,
    }
}
