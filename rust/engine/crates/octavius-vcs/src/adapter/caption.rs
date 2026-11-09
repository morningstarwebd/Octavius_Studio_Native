//! Caption SubsystemAdapter (Phase 3, Item 9).
//!
//! Owns exactly one schema path:
//!   - `project.captions` — top-level `Project.captions` keyed map
//!     (`HashMap<String, Value>`, id-keyed). Presence-merge with per-key
//!     semantics (same matrix as `project.effects`/`project.transitions`):
//!     independent adds merge; same-key divergent adds → typed
//!     `ScalarDivergence`; delete-vs-modify keeps the modifier.
//!
//! Caption tracks/clips are ordinary clips on a `Caption` track — ClipAdapter
//! and TrackAdapter own them (ordering, track closure). Caption styles, text,
//! animation, positions, box-styling and speaker data in `clip.details` ride
//! the details-bag presence merge (ClipAdapter semantics, merged
//! per-detail-key) — they are NOT owned here.
//!
//! Word-level timings, speaker names, sentence/script grouping and language
//! tags (English / Hindi / Hinglish cues) are preserved verbatim through
//! read → diff → merge → restore → write — they are opaque JSON values, never
//! parsed away or coerced. Concurrent same-key edits of a caption record
//! (e.g. two branches changing the same cue's words) fail closed as typed
//! conflicts; fine-grained `words[]`-union merging is deliberately NOT
//! implemented (would be a separate explicit product decision).
//!
//! `clip.details.recordly.*` (screen-recording caption cues incl. word
//! timings) ride the details bag — never parsed, byte-preserved.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::caption_schema::CAPTION_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::Project;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

#[derive(Debug, Default, Clone)]
pub struct CaptionAdapter;

impl CaptionAdapter {
    pub fn new() -> Self { Self }

    fn to_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("captions").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }

    fn is_object(v: &Value) -> bool { v.is_object() }
}

fn vcode(code: &str, path: String, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path, message, severity }
}

impl SubsystemAdapter for CaptionAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::CAPTION) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { CAPTION_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        Ok(SubsystemState::new(self.id(), json!({ "captions": p.captions }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b_map, t_map) = (Self::to_map(base), Self::to_map(target));
        let mut changes = Vec::new();
        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(b_map.keys().cloned()); ids.extend(t_map.keys().cloned());
        for id in ids {
            match (b_map.get(&id), t_map.get(&id)) {
                (None, Some(t)) => changes.push(Change { path: "project.captions".into(), entity_id: Some(id), kind: ChangeKind::Added, before: None, after: Some(t.clone()) }),
                (Some(b), None) => changes.push(Change { path: "project.captions".into(), entity_id: Some(id), kind: ChangeKind::Deleted, before: Some(b.clone()), after: None }),
                (Some(b), Some(t)) if b != t => changes.push(Change { path: "project.captions".into(), entity_id: Some(id), kind: ChangeKind::Modified, before: Some(b.clone()), after: Some(t.clone()) }),
                _ => {}
            }
        }
        Ok(changes)
    }

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let (b, o, t) = (
            Self::to_map(base).into_iter().collect::<std::collections::HashMap<_, _>>(),
            Self::to_map(ours).into_iter().collect::<std::collections::HashMap<_, _>>(),
            Self::to_map(theirs).into_iter().collect::<std::collections::HashMap<_, _>>(),
        );
        let mut conflicts = Vec::new();
        let merged = crate::merge::json_object::merge_keyed_map("project.captions", "project", &b, &o, &t, &mut conflicts);
        let mut captions = Map::new();
        for (k, v) in merged {
            captions.insert(k, v);
        }
        let state = SubsystemState::new(self.id(), json!({ "captions": captions }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur, tgt) = (Self::to_map(&current), Self::to_map(s));
        let mut plan = RestorePlan::new(self.id());
        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(cur.keys().cloned()); ids.extend(tgt.keys().cloned());
        for id in ids {
            match (cur.get(&id), tgt.get(&id)) {
                (None, Some(t)) => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "caption".to_string(), entity_id: id, state: t.clone() }),
                (Some(c), Some(t)) if c != t => plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "caption".to_string(), entity_id: id, field: "project.captions".to_string(), before: c.clone(), after: t.clone() }),
                (Some(c), None) => plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "caption".to_string(), entity_id: id, prior_state: c.clone() }),
                _ => {}
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        for (id, val) in Self::to_map(s) {
            if !Self::is_object(&val) {
                return Err(AdapterError::MalformedProject {
                    subsystem: "caption".to_string(),
                    details: format!("caption '{}' must be a JSON object", id),
                });
            }
            candidate.captions.insert(id, val);
        }
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (id, c) in &p.captions {
            let path = format!("project.captions.{}", id);
            violation_checks(c, id, &path, &mut violations);
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> { Ok(Vec::new()) }
}

fn violation_checks(c: &Value, id: &str, path: &str, violations: &mut Vec<Violation>) {
    let o = match c.as_object() {
        Some(o) => o,
        None => {
            violations.push(vcode("CAPTION_NOT_OBJECT", path.to_string(), format!("caption '{}' must be a JSON object", id), ViolationSeverity::Error));
            return;
        }
    };
    // 1. Identity: map key == caption.id; id non-empty.
    match o.get("id") {
        None => violations.push(vcode("CAPTION_ID_MISSING", path.to_string(), format!("caption '{}' has no id", id), ViolationSeverity::Error)),
        Some(Value::String(s)) if s.is_empty() => violations.push(vcode("CAPTION_ID_MISSING", path.to_string(), format!("caption '{}' has an empty id", id), ViolationSeverity::Error)),
        Some(Value::String(s)) if s != id => violations.push(vcode("CAPTION_ID_MISMATCH", path.to_string(), format!("caption map key '{}' does not match caption.id '{}'", id, s), ViolationSeverity::Error)),
        Some(Value::String(_)) => {} // well-formed: id matches the map key (non-empty enforced above)
        Some(_) => violations.push(vcode("CAPTION_ID_MISSING", path.to_string(), format!("caption '{}' id must be a non-empty string", id), ViolationSeverity::Error)),
    }
    // 2. Timing closure: startMs/endMs finite, >= 0, endMs > startMs.
    let start = o.get("startMs").and_then(num);
    let end = o.get("endMs").and_then(num);
    let (start_v, end_v) = match (start, end) {
        (Some(s), Some(e)) => (s, e),
        _ => {
            violations.push(vcode("CAPTION_TIMING_INVALID", path.to_string(), format!("caption '{}' requires finite startMs/endMs numbers", id), ViolationSeverity::Error));
            (f64::NAN, f64::NAN)
        }
    };
    if start.is_some() && end.is_some() {
        if start_v < 0.0 || end_v < 0.0 {
            violations.push(vcode("CAPTION_TIMING_INVALID", path.to_string(), format!("caption '{}' has negative time bounds (startMs={}, endMs={})", id, start_v, end_v), ViolationSeverity::Error));
        }
        if end_v <= start_v {
            violations.push(vcode("CAPTION_TIMING_INVALID", path.to_string(), format!("caption '{}' requires endMs > startMs (startMs={}, endMs={})", id, start_v, end_v), ViolationSeverity::Error));
        }
    }
    // 3. Content: non-empty text OR non-empty words.
    let text = o.get("text").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let words_ok = o.get("words").and_then(Value::as_array).map(|w| !w.is_empty()).unwrap_or(false);
    if text.is_none() && !words_ok {
        violations.push(vcode("CAPTION_CONTENT_MISSING", path.to_string(), format!("caption '{}' has empty text and no words", id), ViolationSeverity::Error));
    }
    // 4. Words: well-formed entries with sane timings (language/script-agnostic).
    if let Some(words) = o.get("words") {
        match words {
            Value::Array(list) => {
                for (i, w) in list.iter().enumerate() {
                    let wpath = format!("{}.words[{}]", path, i);
                    let wo = match w.as_object() {
                        Some(w) => w,
                        None => {
                            violations.push(vcode("CAPTION_WORDS_INVALID", wpath, format!("word #{} in caption '{}' must be an object", i, id), ViolationSeverity::Error));
                            continue;
                        }
                    };
                    match wo.get("text").and_then(Value::as_str) {
                        Some(s) if !s.trim().is_empty() => {}
                        _ => violations.push(vcode("CAPTION_WORDS_INVALID", wpath.clone(), format!("word #{} in caption '{}' has missing/empty/non-string text", i, id), ViolationSeverity::Error)),
                    }
                    let ws = wo.get("startMs").and_then(num);
                    let we = wo.get("endMs").and_then(num);
                    match (ws, we) {
                        (Some(ws), Some(we)) if ws.is_finite() && we.is_finite() => {
                            if ws < 0.0 || we < ws {
                                violations.push(vcode("CAPTION_WORDS_INVALID", wpath.clone(), format!("word #{} in caption '{}' has invalid timing (startMs={}, endMs={})", i, id, ws, we), ViolationSeverity::Error));
                            }
                            if let (Some(s), Some(e)) = (start, end) {
                                if ws < s - 0.5 || we > e + 0.5 {
                                    violations.push(vcode("CAPTION_WORD_OUTSIDE_CUE", wpath, format!("word #{} in caption '{}' falls outside the cue window ({}..{}); renderer will clip", i, id, s, e), ViolationSeverity::Warning));
                                }
                            }
                        }
                        _ => violations.push(vcode("CAPTION_WORDS_INVALID", wpath, format!("word #{} in caption '{}' requires finite startMs/endMs numbers", i, id), ViolationSeverity::Error)),
                    }
                }
            }
            _ => violations.push(vcode("CAPTION_WORDS_INVALID", path.to_string(), format!("caption '{}' words must be an array", id), ViolationSeverity::Error)),
        }
    }
    // 5. Language: non-empty string if present (e.g. "en", "hi", "hi-en").
    if let Some(l) = o.get("language") {
        match l {
            Value::String(s) if !s.trim().is_empty() => {}
            Value::String(_) => violations.push(vcode("CAPTION_LANGUAGE_INVALID", path.to_string(), format!("caption '{}' language is an empty tag", id), ViolationSeverity::Warning)),
            _ => violations.push(vcode("CAPTION_LANGUAGE_INVALID", path.to_string(), format!("caption '{}' language must be a string", id), ViolationSeverity::Error)),
        }
    }
    // 6. Script (e.g. Devanagari / Latin): non-empty string if present.
    if let Some(s) = o.get("script") {
        match s {
            Value::String(v) if !v.trim().is_empty() => {}
            _ => violations.push(vcode("CAPTION_SCRIPT_INVALID", path.to_string(), format!("caption '{}' script must be a non-empty string", id), ViolationSeverity::Error)),
        }
    }
    // 7. Speaker: non-empty string if present.
    if let Some(s) = o.get("speaker") {
        match s {
            Value::String(v) if !v.trim().is_empty() => {}
            _ => violations.push(vcode("CAPTION_SPEAKER_INVALID", path.to_string(), format!("caption '{}' speaker must be a non-empty string", id), ViolationSeverity::Error)),
        }
    }
    // 8. Style: JSON object if present.
    if let Some(s) = o.get("style") {
        if !s.is_object() {
            violations.push(vcode("CAPTION_STYLE_NOT_OBJECT", path.to_string(), format!("caption '{}' style must be a JSON object", id), ViolationSeverity::Error));
        }
    }
}

// Small helper: finite f64 from a Value::Number (never NaN/inf).
fn num(v: &Value) -> Option<f64> { v.as_f64().filter(|f| f.is_finite()) }
