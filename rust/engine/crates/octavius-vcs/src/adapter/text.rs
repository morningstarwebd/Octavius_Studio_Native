//! Text SubsystemAdapter (Phase 3, Item 10).
//!
//! Text entities are ordinary clips (`clip_type: ClipType::Text`) on
//! `TrackType::Text` tracks. Clip identity, track membership, ordering and
//! type tagging are owned by ClipAdapter/TrackAdapter; position/transform by
//! ClipTransformAdapter; font-related *track-level* animation tracks by
//! KeyframeAdapter; text effects by EffectAdapter.
//!
//! Owns exactly three detail keys (flat presence-merged scalars, web UI is
//! canonical writer — `text-properties-panel.tsx` → `UPDATE_CLIP.details`):
//!   - `clip.details.text` — text content (multi-line allowed; empty string is legal)
//!   - `clip.details.fontFamily` — canonical family name (built-in via
//!     `octavius_core::fonts::FONT_FAMILIES` or custom `project.fonts[].name`)
//!   - `clip.details.fontUrl` — optional explicit font face URL
//!
//! Everything else (rich runs, fontSize, color, fontWeight/style/decoration,
//! letterSpacing, lineHeight, boxBackgroundEnabled/boxColor/boxRadius/boxOpacity,
//! textAlign, textPosition placements, animations/animDurationMs/perWordStaggerMs)
//! rides the details-bag presence merge — byte-preserved, never parsed.
//! Concurrent same-key divergence on those detail keys → typed
//! `ScalarDivergence` conflicts (ours kept; publication blocked until the user
//! resolves).
//!
//! Font REFERENCES are validated for shape here; RESOLUTION against the
//! built-in catalog ∪ `project.fonts` is checked at the publication gate and
//! raises `TEXT_FONT_REFERENCE_MISSING` (Error) — a missing custom face is a
//! dangling dependency, exactly like a dangling transition clip.
//!
//! `project.fonts` itself is NOT owned here (owns nothing beyond the three
//! keys) — it is owned by the FontAdapter (Phase 3, Item 14) and presence-merges
//! keyed on `post_script_name`.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::text_schema::TEXT_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{ClipType, Project};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const KEYS: [&str; 3] = ["text", "fontFamily", "fontUrl"];

#[derive(Debug, Default, Clone)]
pub struct TextAdapter;

impl TextAdapter {
    pub fn new() -> Self { Self }

    fn to_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("clips").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }

    fn owned_view(c: &octavius_core::model::Clip) -> Option<Value> {
        let mut m = Map::new();
        for k in KEYS {
            if let Some(v) = c.details.get(k) { m.insert(k.into(), v.clone()); }
        }
        if m.is_empty() { None } else { Some(Value::Object(m)) }
    }
}

fn vcode(code: &str, path: String, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path, message, severity }
}

// Normalize a font family/url comparison key (case-insensitive, trimmed).
fn font_key(v: &str) -> String { v.trim().to_ascii_lowercase() }

// Bundled fonts shipped with the editor (TS `data/fonts/bundled.ts` — preview
// and native renderer resolve them without a network fetch). Mirror kept in
// sync by inspection: changes there must be reflected here and in the audit.
const BUNDLED_FAMILIES: &[&str] = &["inter", "jetbrains mono"];

fn known_text_family(p: &Project, family: &str) -> bool {
    let key = font_key(family);
    // Bundled faces (source of truth: TS data/fonts/bundled.ts).
    if BUNDLED_FAMILIES.iter().any(|f| *f == key) {
        return true;
    }
    // Built-in Google-fonts catalog (generated from the source JSON).
    if octavius_core::fonts::FONT_FAMILIES
        .iter()
        .any(|f| font_key(&f.family) == key || f.family.to_ascii_lowercase() == key)
    {
        return true;
    }
    // Custom fonts referenced by the project itself.
    p.fonts.iter().any(|f| font_key(&f.name) == key || font_key(&f.post_script_name) == key)
}

impl SubsystemAdapter for TextAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::TEXT) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { TEXT_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut clips = Map::new();
        for (id, clip) in &p.clips {
            if let Some(v) = Self::owned_view(clip) { clips.insert(id.clone(), v); }
        }
        Ok(SubsystemState::new(self.id(), json!({ "clips": clips }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b_map, t_map) = (Self::to_map(base), Self::to_map(target));
        let mut changes = Vec::new();
        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(b_map.keys().cloned()); ids.extend(t_map.keys().cloned());
        for id in ids {
            let b = b_map.get(&id);
            let t = t_map.get(&id);
            for key in KEYS {
                let (bv, tv) = (b.and_then(|v| v.get(key)), t.and_then(|v| v.get(key)));
                let path = format!("clip.details.{key}");
                match (bv, tv) {
                    (Some(b), Some(t)) if b != t => changes.push(Change { path, entity_id: Some(id.clone()), kind: ChangeKind::Modified, before: Some(b.clone()), after: Some(t.clone()) }),
                    (None, Some(t)) => changes.push(Change { path, entity_id: Some(id.clone()), kind: ChangeKind::Added, before: None, after: Some(t.clone()) }),
                    (Some(b), None) => changes.push(Change { path, entity_id: Some(id.clone()), kind: ChangeKind::Deleted, before: Some(b.clone()), after: None }),
                    _ => {}
                }
            }
        }
        Ok(changes)
    }

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let (b, o, t) = (Self::to_map(base), Self::to_map(ours), Self::to_map(theirs));
        let mut conflicts = Vec::new();
        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(b.keys().cloned()); ids.extend(o.keys().cloned()); ids.extend(t.keys().cloned());
        let mut out = Map::new();
        let empty = json!({});
        for id in ids {
            let bv = b.get(&id).unwrap_or(&empty);
            let oo = o.get(&id).unwrap_or(&empty);
            let tt = t.get(&id).unwrap_or(&empty);
            let mut merged_obj = oo.clone();
            crate::merge::json_object::merge_json_object("clip.details", "clip", &id, Some(bv), oo, tt, &mut merged_obj, &mut conflicts);
            if merged_obj.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
                out.insert(id, merged_obj);
            }
        }
        let state = SubsystemState::new(self.id(), json!({ "clips": out }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur, tgt) = (Self::to_map(&current), Self::to_map(s));
        let mut plan = RestorePlan::new(self.id());
        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(cur.keys().cloned()); ids.extend(tgt.keys().cloned());
        for id in ids {
            let (cv, tv) = (cur.get(&id), tgt.get(&id));
            if cv == tv {
                continue;
            }
            plan.mutations.push(RestoreMutation::FieldChanged {
                entity_type: "clip".to_string(),
                entity_id: id,
                field: "clip.details".to_string(),
                before: cv.cloned().unwrap_or(Value::Null),
                after: tv.cloned().unwrap_or(Value::Null),
            });
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        for (id, val) in Self::to_map(s) {
            let Some(clip) = candidate.clips.get_mut(&id) else {
                return Err(AdapterError::InvalidReference {
                    subsystem: "text".into(),
                    details: format!("clip '{}' missing; cannot apply text details", id),
                });
            };
            let Some(obj) = clip.details.as_object_mut() else {
                return Err(AdapterError::MalformedProject {
                    subsystem: "text".into(),
                    details: format!("clip '{}' has non-object details", id),
                });
            };
            for key in KEYS {
                match val.get(key) {
                    None => {}
                    Some(v) if v.is_null() => { obj.remove(key); }
                    Some(v) => { obj.insert(key.to_string(), v.clone()); }
                }
            }
        }
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (id, clip) in &p.clips {
            let d = &clip.details;
            // Shape rules (only when the keys are present — absence is legal for unstyled prose).
            if let Some(v) = d.get("text") {
                match v {
                    Value::String(_) => {}
                    other => violations.push(vcode("TEXT_SHAPE_INVALID", format!("clip.{}.details.text", id), format!("clip '{}' details.text must be a string, got {}", id, other), ViolationSeverity::Error)),
                }
            }
            if let Some(v) = d.get("fontFamily") {
                match v {
                    Value::String(_) => {}
                    other => violations.push(vcode("TEXT_SHAPE_INVALID", format!("clip.{}.details.fontFamily", id), format!("clip '{}' details.fontFamily must be a string, got {}", id, other), ViolationSeverity::Error)),
                }
            }
            if let Some(v) = d.get("fontUrl") {
                match v {
                    Value::Null | Value::String(_) => {}
                    other => violations.push(vcode("TEXT_SHAPE_INVALID", format!("clip.{}.details.fontUrl", id), format!("clip '{}' details.fontUrl must be a string or null, got {}", id, other), ViolationSeverity::Error)),
                }
            }
            // Reference resolution — TEXT_TYPE_ONLY: applies to clips of type text/caption.
            if matches!(clip.clip_type, ClipType::Text | ClipType::Caption) {
                if let Some(fam) = d.get("fontFamily").and_then(Value::as_str) {
                    if !fam.trim().is_empty() && !known_text_family(p, fam) {
                        violations.push(vcode(
                            "TEXT_FONT_REFERENCE_MISSING",
                            format!("clip.{}.details.fontFamily", id),
                            format!("clip '{}' references font family '{}' which is not in the built-in catalog or project.fonts; add the face or change the family", id, fam),
                            ViolationSeverity::Error,
                        ));
                    }
                }
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> { Ok(Vec::new()) }
}
