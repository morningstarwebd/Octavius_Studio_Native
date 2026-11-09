//! Audio SubsystemAdapter (Phase 3, Item 8).
//!
//! Owns exactly two schema paths (flat detail keys; web UI and native app are
//! canonical writers):
//!   - `clip.details.fadeInMs` — fade-in duration, clip-local f64 ms (0 = clip
//!     start; absent means no fade).
//!   - `clip.details.fadeOutMs` — fade-out duration, clip-local f64 ms.
//!
//! Explicitly NOT owned here (single-ownership; reuse via relationship):
//!   - Clip volume / gain percent (`clip.details.volume`) and mute
//!     (`clip.details.muted`) — ClipTransformAdapter (Item 3). AudioAdapter
//!     validates neither and never writes either.
//!   - Gain/volume automation envelopes and ducking lanes — persisted as
//!     keyframe tracks under `project.keyframes_by_clip[clip]["volume"]` (or
//!     `effect.{effectId}.{param}` for effect lanes); owned by KeyframeAdapter
//!     (Item 5). The frozen UI behaviour leaves such tracks behind when their
//!     target effect is removed (`REMOVE_EFFECT` does not prune them); they
//!     are inert by contract and are deliberately NOT a publication-gate
//!     violation.
//!   - Audio effect rack instances (`clip.applied_effects`) — EffectAdapter
//!     (Item 4).
//!   - Track mute/pairing (`track.muted`, `track.paired_track_id`) —
//!     TrackAdapter (Phase 2).
//!   - Channel/routing/pan/stereo configuration — NOT represented anywhere in
//!     the project model; inventing persistence for it would violate backward
//!     compatibility. Out of scope.
//!
//! Fades die atomically with the owning clip (details bag). No cross-entity
//! relationship exists to maintain, so no deletion cascade is required.
//!
//! Unit notes: fades are f64 milliseconds clip-local, matching
//! `clip.display`/`clip.trim`. The rational `SequenceTimebase` governs frame
//! grids only; sample positions are never persisted and no sample-rate
//! conversion happens here.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::audio_schema::AUDIO_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{Project, Clip};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const KEYS: [&str; 2] = ["fadeInMs", "fadeOutMs"];

#[derive(Debug, Default, Clone)]
pub struct AudioAdapter;

impl AudioAdapter {
    pub fn new() -> Self { Self }

    fn owned_view(c: &Clip) -> Option<Value> {
        let mut m = Map::new();
        for k in KEYS {
            if let Some(v) = c.details.get(k) { m.insert(k.into(), v.clone()); }
        }
        if m.is_empty() { None } else { Some(Value::Object(m)) }
    }

    fn to_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("clips").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }
}

fn vcode(code: &str, path: String, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path, message, severity }
}

/// Returns Some(ms) if the fade value is a well-formed, finite, >= 0 number;
/// otherwise pushes an Error violation and returns None.
fn fade_val(v: Option<&Value>, code: &str, path: &str, violations: &mut Vec<Violation>) -> Option<f64> {
    match v {
        None => None,
        Some(Value::Number(n)) => match n.as_f64() {
            Some(f) if f.is_finite() && f >= 0.0 => Some(f),
            Some(f) => {
                violations.push(vcode(code, path.to_string(), format!("fade must be finite and >= 0, got {f}"), ViolationSeverity::Error));
                None
            }
            None => {
                violations.push(vcode(code, path.to_string(), "fade is not representable as f64".to_string(), ViolationSeverity::Error));
                None
            }
        },
        Some(_) => {
            violations.push(vcode(code, path.to_string(), "fade must be a JSON number".to_string(), ViolationSeverity::Error));
            None
        }
    }
}

impl SubsystemAdapter for AudioAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::AUDIO) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { AUDIO_SCHEMA }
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
                return Err(AdapterError::InvalidReference { subsystem: "audio".into(), details: format!("clip '{id}' missing; cannot apply audio details") });
            };
            let Some(obj) = clip.details.as_object_mut() else {
                return Err(AdapterError::MalformedProject { subsystem: "audio".into(), details: format!("clip '{id}' has non-object details") });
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
            let path_in = format!("clip.{id}.details.fadeInMs");
            let path_out = format!("clip.{id}.details.fadeOutMs");
            let fade_in = fade_val(d.get("fadeInMs"), "AUDIO_FADE_IN_INVALID", &path_in, &mut violations);
            let fade_out = fade_val(d.get("fadeOutMs"), "AUDIO_FADE_OUT_INVALID", &path_out, &mut violations);
            let dur = clip.display.to - clip.display.from;
            if let Some(fi) = fade_in {
                if dur > 0.0 && fi > dur {
                    violations.push(vcode("AUDIO_FADE_IN_EXCEEDS_DURATION", path_in, format!("fadeInMs {fi} exceeds clip display duration {dur} ms; renderer falls back to full-length ramp"), ViolationSeverity::Warning));
                }
            }
            if let Some(fo) = fade_out {
                if dur > 0.0 && fo > dur {
                    violations.push(vcode("AUDIO_FADE_OUT_EXCEEDS_DURATION", path_out, format!("fadeOutMs {fo} exceeds clip display duration {dur} ms; renderer falls back to full-length ramp"), ViolationSeverity::Warning));
                }
            }
            if let (Some(fi), Some(fo)) = (fade_in, fade_out) {
                if dur > 0.0 && fi + fo > dur {
                    violations.push(vcode("AUDIO_FADES_OVERLAP", format!("clip.{id}.details"), format!("fadeInMs ({fi}) + fadeOutMs ({fo}) exceeds clip display duration {dur} ms; fade curves overlap"), ViolationSeverity::Warning));
                }
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> { Ok(Vec::new()) }
}
