//! Mask & matte SubsystemAdapter (Phase 3, Item 6) — Option 1: clip-scope only.
//!
//! Owns exactly seven schema paths (disjoint from ClipAdapter and EffectAdapter):
//!   clip.details.masks.masks        — typed clip masks (ordered)
//!   clip.details.maskAssets.assets  — clip-scoped shared mask asset registry
//!   clip.is_rotoscope_subject       — rotoscope provenance (typed bool)
//!   clip.rotoscope_source_track_id  — rotoscope provenance (track reference)
//!   clip.rotoscope_matte_set_id     — rotoscope provenance (matte set reference)
//!   clip.rotoscope_matte_version    — rotoscope provenance
//!   clip.rotoscope_matte_quality    — rotoscope provenance
//!
//! Out of scope (Explicitly DEFERRED): effect-level `effectMasks.masks[]` inside
//! `applied_effects[].params`, owned by EffectAdapter; `pathKeyframes` are not yet
//! validated; `rotoscopeMatteSetId` name mapping is provisional (model naming
//! mismatch between clip provenance and UI/selection naming conventions).
//!
//! Merge semantics: presence-aware per-mask id (see `merge::masks`),
//! ordered simple-bag for points; independent additions merge cleanly; whole-mask
//! concurrent divergence conflicts explicitly; delete-vs-modify keeps modifier.
//!
//! Validation: gated on the publication path — ids must be non-empty, feather
//! 0..=100, opacity 0..=1, mask types in {oval,rectangle,custom,matte}, referenced
//! maskAssetId must exist in the same clip, rotoscope references must resolve.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::mask_schema::MASK_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::Project;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

#[derive(Debug, Default, Clone)]
pub struct MaskAdapter;

impl MaskAdapter {
    pub fn new() -> Self { Self }

    fn owned_view(clip: &octavius_core::model::Clip) -> Value {
        json!({
            "masks": clip.details.get("masks").cloned().unwrap_or(json!({ "masks": [] })),
            "maskAssets": clip.details.get("maskAssets").cloned().unwrap_or(json!({ "assets": [] })),
            "rotoscope": {
                "is_rotoscope_subject": clip.is_rotoscope_subject,
                "rotoscope_source_track_id": clip.rotoscope_source_track_id,
                "rotoscope_matte_set_id": clip.rotoscope_matte_set_id,
                "rotoscope_matte_version": clip.rotoscope_matte_version,
                "rotoscope_matte_quality": clip.rotoscope_matte_quality,
            },
        })
    }

    fn clips_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("clips").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }

    fn check_scalar_types(m: &Value, clip_id: &str, field: &str, violations: &mut Vec<Violation>) {
        if let Some(obj) = m.as_object() {
            if let Some(feather) = obj.get("feather") {
                match feather.as_f64() {
                    Some(f) if (0.0..=100.0).contains(&f) => {}
                    Some(f) => violations.push(vcode("MASK_FEATHER_OUT_OF_RANGE", &format!("clip.{}.details.masks.{}.masks.*.feather", clip_id, field), format!("Clip '{}' mask feather must be in [0, 100], got {}", clip_id, f), ViolationSeverity::Error)),
                    None => violations.push(vcode("MASK_FEATHER_INVALID", &format!("clip.{}.details.masks.{}.masks.*.feather", clip_id, field), format!("Clip '{}' mask feather must be a finite number", clip_id), ViolationSeverity::Error)),
                }
            }
            if let Some(opacity) = obj.get("opacity") {
                match opacity.as_f64() {
                    Some(f) if (0.0..=1.0).contains(&f) => {}
                    Some(f) => violations.push(vcode("MASK_OPACITY_OUT_OF_RANGE", &format!("clip.{}.details.masks.{}.masks.*.opacity", clip_id, field), format!("Clip '{}' mask opacity must be in [0, 1], got {}", clip_id, f), ViolationSeverity::Error)),
                    None => violations.push(vcode("MASK_OPACITY_INVALID", &format!("clip.{}.details.masks.{}.masks.*.opacity", clip_id, field), format!("Clip '{}' mask opacity must be a finite number", clip_id), ViolationSeverity::Error)),
                }
            }
            if let Some(enabled) = obj.get("enabled") {
                if !enabled.is_boolean() {
                    violations.push(vcode("MASK_ENABLED_INVALID", &format!("clip.{}.details.masks.{}.masks.*.enabled", clip_id, field), format!("Clip '{}' mask enabled must be a boolean", clip_id), ViolationSeverity::Error));
                }
            }
            if let Some(mtype) = obj.get("type") {
                match mtype.as_str() {
                    Some("oval") | Some("rectangle") | Some("custom") | Some("matte") => {}
                    _ => violations.push(vcode("MASK_TYPE_INVALID", &format!("clip.{}.details.masks.{}.masks.*.type", clip_id, field), format!("Clip '{}' mask type must be one of oval|rectangle|custom|matte", clip_id), ViolationSeverity::Error)),
                }
            }
        }
    }
}

impl SubsystemAdapter for MaskAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::MASK) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { MASK_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b_map, t_map) = (Self::clips_map(base), Self::clips_map(target));
        let mut changes = Vec::new();
        for (id, tv) in &t_map {
            match b_map.get(id) {
                None => changes.push(Change { path: "clip.details.masks".into(), entity_id: Some(id.clone()), kind: ChangeKind::Added, before: None, after: Some(tv.clone()) }),
                Some(bv) if bv != tv => {
                    for field in ["masks", "maskAssets", "rotoscope"] {
                        if bv.get(field) != tv.get(field) {
                            changes.push(Change { path: format!("clip.details.masks.{}", field), entity_id: Some(id.clone()), kind: ChangeKind::Modified, before: bv.get(field).cloned(), after: tv.get(field).cloned() });
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, bv) in &b_map {
            if !t_map.contains_key(id) {
                changes.push(Change { path: "clip.details.masks".into(), entity_id: Some(id.clone()), kind: ChangeKind::Deleted, before: Some(bv.clone()), after: None });
            }
        }
        Ok(changes)
    }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut clips = Map::new();
        for (id, clip) in &p.clips {
            clips.insert(id.clone(), Self::owned_view(clip));
        }
        Ok(SubsystemState::new(self.id(), json!({ "clips": clips }), 2))
    }

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let (b_c, o_c, t_c) = (Self::clips_map(base), Self::clips_map(ours), Self::clips_map(theirs));
        let mut conflicts = Vec::new();

        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(b_c.keys().cloned()); ids.extend(o_c.keys().cloned()); ids.extend(t_c.keys().cloned());

        let mut merged = Map::new();
        // Normalize every tuple through the same presence rules as the
        // production path: merge_mask_bag/merge_mask_asset_bag already encode
        // one-sided adds, delete-vs-unchanged, delete-vs-modify (modifier
        // kept) and both-added conflicts — they accept empty default bags for
        // absent sides, so there is no divergent fallthrough arm.
        let default_masks = json!({ "masks": [] });
        let default_assets = json!({ "assets": [] });
        let default_roto = json!({});
        let bag = |side: Option<&Map<String, Value>>, key: &str, default: &Value| -> Value {
            side.and_then(|s| s.get(key).cloned()).unwrap_or_else(|| default.clone())
        };
        for id in ids {
            let bb_o = b_c.get(&id).and_then(|v| v.as_object());
            let oo_o = o_c.get(&id).and_then(|v| v.as_object());
            let tt_o = t_c.get(&id).and_then(|v| v.as_object());
            let (mb, mo, mt) = (bag(bb_o, "masks", &default_masks), bag(oo_o, "masks", &default_masks), bag(tt_o, "masks", &default_masks));
            let (ab, ao, at) = (bag(bb_o, "maskAssets", &default_assets), bag(oo_o, "maskAssets", &default_assets), bag(tt_o, "maskAssets", &default_assets));
            let (rb, ro, rt) = (bag(bb_o, "rotoscope", &default_roto), bag(oo_o, "rotoscope", &default_roto), bag(tt_o, "rotoscope", &default_roto));

            let masks_merged = if mo == mt {
                mo
            } else {
                crate::merge::masks::merge_mask_bag("masks", &mb, &mo, &mt, "clip.details.masks.masks", &id, &mut conflicts)
            };
            let assets_merged = if ao == at {
                ao
            } else {
                crate::merge::masks::merge_mask_asset_bag(&ab, &ao, &at, "clip.details.maskAssets.assets", &id, &mut conflicts)
            };
            let roto_merged = if ro == rt {
                ro
            } else {
                let mut robj = ro.clone();
                crate::merge::json_object::merge_json_object("clip.rotoscope", "clip", &id, Some(&rb), &ro, &rt, &mut robj, &mut conflicts);
                robj
            };

            // Skip clips whose merged bag is exactly the empty defaults
            // (nothing to restore or preserve); otherwise emit the residue.
            let masks_empty = masks_merged.get("masks").and_then(Value::as_array).map(|a| a.is_empty()).unwrap_or(true);
            let assets_empty = assets_merged.get("assets").and_then(Value::as_array).map(|a| a.is_empty()).unwrap_or(true);
            let roto_empty = roto_merged.as_object().map(|o| o.is_empty()).unwrap_or(true);
            if masks_empty && assets_empty && roto_empty { continue; }

            let mut out = Map::new();
            out.insert("masks".to_string(), masks_merged);
            out.insert("maskAssets".to_string(), assets_merged);
            out.insert("rotoscope".to_string(), roto_merged);
            merged.insert(id, Value::Object(out));
        }

        let state = SubsystemState::new(self.id(), json!({ "clips": merged }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur, tgt) = (Self::clips_map(&current), Self::clips_map(s));
        let mut plan = RestorePlan::new(self.id());
        for (id, tv) in &tgt {
            match cur.get(id) {
                None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "clip".to_string(), entity_id: id.clone(), state: tv.clone() }),
                Some(cv) if cv != tv => {
                    for field in ["masks", "maskAssets", "rotoscope"] {
                        if cv.get(field) != tv.get(field) {
                            plan.mutations.push(RestoreMutation::FieldChanged {
                                entity_type: "clip".to_string(),
                                entity_id: id.clone(),
                                field: format!("project.clip.{}.{}", id, field),
                                before: cv.get(field).cloned().unwrap_or(Value::Null),
                                after: tv.get(field).cloned().unwrap_or(Value::Null),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, cv) in &cur {
            if !tgt.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "clip".to_string(), entity_id: id.clone(), prior_state: cv.clone() });
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        for (id, val) in Self::clips_map(s) {
            let Some(clip) = candidate.clips.get_mut(&id) else {
                return Err(AdapterError::InvalidReference {
                    subsystem: self.id().to_string(),
                    details: format!("clip '{}' missing; MaskAdapter::write cannot create clips; apply the ClipAdapter candidate first", id),
                });
            };
            if let Some(v) = val.get("masks") {
                let d = clip.details.as_object_mut().ok_or_else(|| AdapterError::MalformedProject { subsystem: self.id().to_string(), details: format!("clip '{}' has non-object details", id) })?;
                d.insert("masks".to_string(), v.clone());
            }
            if let Some(v) = val.get("maskAssets") {
                let d = clip.details.as_object_mut().ok_or_else(|| AdapterError::MalformedProject { subsystem: self.id().to_string(), details: format!("clip '{}' has non-object details", id) })?;
                d.insert("maskAssets".to_string(), v.clone());
            }
            if let Some(v) = val.get("rotoscope") {
                super::mask_write::apply_rotoscope(clip, v, &id)?;
            }
        }
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (id, clip) in &p.clips {
            let d = &clip.details;
            if let Some(mb) = d.get("masks") {
                let Some(mask_root) = mb.as_object() else {
                    violations.push(vcode("MASK_BAG_NOT_OBJECT", &format!("clip.{}.details.masks", id), format!("Clip '{}' details.masks must be an object", id), ViolationSeverity::Error));
                    continue;
                };
                if let Some(list) = mask_root.get("masks").and_then(|v| v.as_array()) {
                    let mut seen = HashSet::new();
                    for (i, m) in list.iter().enumerate() {
                        Self::check_scalar_types(m, id, &format!("{i}"), &mut violations);
                        if let Some(mobj) = m.as_object() {
                            let Some(kid) = mobj.get("id").and_then(|v| v.as_str()) else {
                                violations.push(vcode("MASK_ID_MISSING", &format!("clip.{}.details.masks.masks[{}]", id, i), format!("Clip '{}' mask #{} has no id (asset references require stable identity)", id, i), ViolationSeverity::Error));
                                continue;
                            };
                            if !seen.insert(kid.to_string()) {
                                violations.push(vcode("MASK_DUPLICATE_ID", &format!("clip.{}.details.masks.masks", id), format!("Clip '{}' has duplicate mask id '{}'", id, kid), ViolationSeverity::Error));
                            }
                            if let Some(bound) = mobj.get("maskAssetId").and_then(|v| v.as_str()) {
                                let found = d.get("maskAssets")
                                    .and_then(|a| a.as_object())
                                    .and_then(|o| o.get("assets"))
                                    .and_then(|a| a.as_array())
                                    .map(|arr| arr.iter().any(|a| a.get("id").and_then(|v| v.as_str()) == Some(bound)))
                                    .unwrap_or(false);
                                if !found {
                                    violations.push(vcode("MASK_DANGLING_ASSET_REF", &format!("clip.{}.details.masks.masks[{}].maskAssetId", id, i), format!("Clip '{}' mask '{}' references missing asset '{}'", id, kid, bound), ViolationSeverity::Error));
                                }
                            }
                        }
                    }
                }
            }
            if let Some(ab) = d.get("maskAssets") {
                let Some(a_root) = ab.as_object() else {
                    violations.push(vcode("MASK_ASSETS_BAG_NOT_OBJECT", &format!("clip.{}.details.maskAssets", id), format!("Clip '{}' details.maskAssets must be an object", id), ViolationSeverity::Error));
                    continue;
                };
                if let Some(list) = a_root.get("assets").and_then(|v| v.as_array()) {
                    let mut seen = HashSet::new();
                    for (i, a) in list.iter().enumerate() {
                        let Some(obj) = a.as_object() else { continue };
                        let Some(kid) = obj.get("id").and_then(|v| v.as_str()) else {
                            violations.push(vcode("MASK_ASSET_ID_MISSING", &format!("clip.{}.details.maskAssets.assets[{}]", id, i), format!("Clip '{}' mask asset #{} has no id", id, i), ViolationSeverity::Error));
                            continue;
                        };
                        if !seen.insert(kid.to_string()) {
                            violations.push(vcode("MASK_ASSET_DUPLICATE_ID", &format!("clip.{}.details.maskAssets.assets", id), format!("Clip '{}' has duplicate mask asset id '{}'", id, kid), ViolationSeverity::Error));
                        }
                    }
                }
            }
            // Rotoscope provenance reference checks.
            if let Some(ref r) = clip.rotoscope_source_track_id {
                if !p.tracks.contains_key(r) {
                    violations.push(vcode("ROTOSCOPE_DANGLING_TRACK_REF", &format!("clip.{}.rotoscope_source_track_id", id), format!("Clip '{}' rotoscope_source_track_id references missing track '{}'", id, r), ViolationSeverity::Error));
                }
            }
            if clip.rotoscope_matte_version == Some(0) {
                violations.push(vcode("ROTOSCOPE_MATTE_VERSION_ZERO", &format!("clip.{}.rotoscope_matte_version", id), format!("Clip '{}' rotoscope_matte_version must be >= 1", id), ViolationSeverity::Error));
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        Ok(Vec::new()) // masks reference only project-local assets/tracks; no external dependencies
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

