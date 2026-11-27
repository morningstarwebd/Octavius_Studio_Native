//! Keyframe merge & validation helpers (Phase 3, Item 5). Extracted from
//! `keyframe.rs` to keep modules small and cohesive; semantics identical.

use serde_json::{Map, Value};
use std::collections::BTreeSet;

use crate::adapter::types::{Violation, ViolationSeverity};
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

/// Merge of the per-clip nested track maps by whole-track presence semantics.
pub(super) fn merge_track_map(
    prefix: &str,
    clip_id: &str,
    base: Option<&Value>,
    ours: &Value,
    theirs: &Value,
    conflicts: &mut Vec<MergeConflict>,
) -> Map<String, Value> {
    let mut keys = BTreeSet::new();
    for side in [base, Some(ours), Some(theirs)].into_iter().flatten() {
        if let Some(obj) = side.as_object() {
            keys.extend(obj.keys().cloned());
        }
    }
    let mut out = Map::new();
    for prop in keys {
        let path = format!("{}.{}.{}", prefix, clip_id, prop);
        let (b, o, t) = (base.and_then(|v| v.get(&prop)), ours.get(&prop), theirs.get(&prop));
        match (b, o, t) {
            (Some(_b), Some(o), Some(t)) if o == t => { out.insert(prop, o.clone()); }
            (Some(b), Some(o), Some(t)) if b == t && b != o => { out.insert(prop, o.clone()); }
            (Some(b), Some(o), Some(t)) if b == o && b != t => { out.insert(prop, t.clone()); }
            (Some(_b), Some(o), Some(_t)) => {
                conflicts.push(MergeConflict::new(&path, "keyframe_track", clip_id,
                    ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                    format!("Divergent keyframe edits on property '{}' for clip '{}'", prop, clip_id)));
                out.insert(prop, o.clone());
            }
            (Some(_b), Some(o), None) if _b == o => {} // deleted on theirs
            (Some(_), Some(o), None) => {
                conflicts.push(MergeConflict::new(&path, "keyframe_track", clip_id,
                    ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1,
                    format!("Keyframe track modified in ours but deleted in theirs (clip '{}', property '{}'); modifier kept", clip_id, prop)));
                out.insert(prop, o.clone());
            }
            (Some(_b), None, Some(t)) if _b == t => {} // deleted on ours
            (Some(_), None, Some(t)) => {
                conflicts.push(MergeConflict::new(&path, "keyframe_track", clip_id,
                    ConflictKind::ModifiedDeleted, ConflictSide::Ours, 1,
                    format!("Keyframe track modified in theirs but deleted in ours (clip '{}', property '{}'); modifier kept", clip_id, prop)));
                out.insert(prop, t.clone());
            }
            (Some(_), None, None) => {} // deleted both
            (None, Some(o), None) => { out.insert(prop, o.clone()); }
            (None, None, Some(t)) => { out.insert(prop, t.clone()); }
            (None, Some(o), Some(t)) if o == t => { out.insert(prop, o.clone()); }
            (None, Some(o), Some(_t)) => {
                conflicts.push(MergeConflict::new(&path, "keyframe_track", clip_id,
                    ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                    format!("Conflicting keyframe track additions (clip '{}', property '{}')", clip_id, prop)));
                out.insert(prop, o.clone());
            }
            (None, None, None) => {}
        }
    }
    out
}

/// Loose, legacy-tolerant track check. Legacy projects may contain duplicate
/// timestamps and entries without ids; those are preserved verbatim and warned
/// on, never silently deduplicated. Current writers never create duplicates:
/// `octavius-core::keyframes::add_keyframe` replaces at the same time.
/// Rejects only structural garbage: non-object track, missing/typed-wrong
/// `keyframes`, non-finite or missing `time` in an entry.
pub(crate) fn parse_track_loose(prop: &str, val: &Value) -> Option<(Vec<f64>, Vec<String>)> {
    let _ = prop;
    let obj = val.as_object()?;
    let kfs = obj.get("keyframes")?.as_array()?;
    let mut times = Vec::with_capacity(kfs.len());
    let mut modes = Vec::new();
    for kf in kfs {
        let time = kf.get("time")?.as_f64()?;
        if !time.is_finite() { return None; }
        times.push(time);
        if let Some(mode) = kf.get("interpolation").and_then(|v| v.as_str()) {
            modes.push(mode.to_string());
        }
    }
    Some((times, modes))
}

pub(super) fn validate_track(clip_id: &str, prop: &str, val: &Value, violations: &mut Vec<Violation>) {
    match parse_track_loose(prop, val) {
        None => violations.push(vcode(
            "KF_TRACK_NOT_PARSEABLE", &format!("project.keyframes_by_clip.{}.{}", clip_id, prop),
            format!("Clip '{}' keyframe track '{}' must be a JSON object with a 'keyframes' array of finite-time entries", clip_id, prop),
            ViolationSeverity::Error,
        )),
        Some((mut times, modes)) => {
            times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mut i = 1;
            while i < times.len() {
                if times[i] == times[i - 1] {
                    violations.push(vcode(
                        "DUPLICATE_KEYFRAME_TIME", &format!("project.keyframes_by_clip.{}.{}", clip_id, prop),
                        format!("Clip '{}' track '{}' has duplicate keyframe time {}", clip_id, prop, times[i]),
                        ViolationSeverity::Warning,
                    ));
                }
                i += 1;
            }
            let mut reported = BTreeSet::new();
            for mode in modes {
                if !octavius_core::keyframes::is_known_interpolation(&mode)
                    && reported.insert(mode.clone())
                {
                    violations.push(vcode(
                        "UNKNOWN_KEYFRAME_INTERPOLATION", &format!("project.keyframes_by_clip.{}.{}", clip_id, prop),
                        format!("Clip '{}' track '{}' carries unknown interpolation '{}'; legacy data keeps a linear fallback", clip_id, prop, mode),
                        ViolationSeverity::Warning,
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase0_duplicate_time_is_a_warning_not_an_error() {
        let track = serde_json::json!({
            "property": "opacity",
            "keyframes": [
                { "time": 0.0, "value": 0.0 },
                { "time": 0.0, "value": 1.0 }
            ]
        });
        let mut violations = Vec::new();
        validate_track("c1", "opacity", &track, &mut violations);
        assert!(
            violations.iter().any(|v| v.code == "DUPLICATE_KEYFRAME_TIME"),
            "duplicate time must currently be reported"
        );
        assert!(
            violations
                .iter()
                .all(|v| !matches!(v.severity, ViolationSeverity::Error)),
            "VCS currently warns rather than blocking duplicate timestamps"
        );
    }

    #[test]
    fn phase1_unknown_interpolation_is_a_publication_warning() {
        let track = serde_json::json!({
            "property": "opacity",
            "keyframes": [
                { "time": 0.0, "value": 0.0, "interpolation": "mystery-mode" }
            ]
        });
        let mut violations = Vec::new();
        validate_track("c1", "opacity", &track, &mut violations);
        let found = violations
            .iter()
            .find(|v| v.code == "UNKNOWN_KEYFRAME_INTERPOLATION")
            .expect("unknown interpolation must be reported");
        assert!(matches!(found.severity, ViolationSeverity::Warning));
    }
}
