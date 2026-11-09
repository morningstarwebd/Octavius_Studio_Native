//! Dot-separated JSON-path accessors used by path-aware conflict resolution
//! (Phase 3 remediation, F-1).
//!
//! Conflict paths are emitted as `<prefix>.<seg1>.<seg2>...` where segments
//! are object keys. Paths never carry array indices (divergent array values
//! conflict at the array's own key). When a key segment contains dots, a
//! whole-remainder literal lookup is attempted at each level, so a flat map
//! key like `a.b` is matched before splitting — never silently re-routed.

use serde_json::Value;

/// Decompose a raw dotted remainder into the actual key sequence stored in
/// `side`, preferring an exact segment match at each level and falling back
/// to a literal remainder match. Returns `None` when `side` holds no value at
/// the path (i.e. that side deleted it). The chosen sequence is applied
/// unambiguously by `set_within`/`delete_within`.
pub fn resolve_keys_in(side: &Value, raw: &str) -> Option<Vec<String>> {
    let mut keys = Vec::new();
    let mut current = side;
    let segs: Vec<&str> = raw.split('.').collect();
    let mut i = 0;
    while i < segs.len() {
        let obj = current.as_object()?;
        if let Some(v) = obj.get(segs[i]) {
            keys.push(segs[i].to_string());
            current = v;
            i += 1;
        } else {
            let remainder = segs[i..].join(".");
            obj.get(&remainder)?;
            keys.push(remainder);
            return Some(keys);
        }
    }
    Some(keys)
}

/// Read the value at `segments` inside `value`. Returns `None` when absent
/// (or when a parent is not an object).
pub fn get_within<'a>(value: &'a Value, segments: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for (i, seg) in segments.iter().enumerate() {
        let obj = current.as_object()?;
        if let Some(v) = obj.get(*seg) {
            current = v;
        } else {
            let remainder = segments[i..].join(".");
            return obj.get(&remainder);
        }
    }
    Some(current)
}

/// Set `value` at `segments` inside `root`, creating intermediate objects as
/// needed. Returns false if an existing non-object parent blocks traversal.
pub fn set_within(root: &mut Value, segments: &[String], value: Value) -> bool {
    let Some((last, parents)) = segments.split_last() else { return false; };
    let mut current = root;
    for seg in parents {
        let Some(obj) = current.as_object_mut() else { return false; };
        if !obj.get(seg).map(|v| v.is_object()).unwrap_or(false) {
            if obj.contains_key(seg) {
                return false; // existing non-object blocks traversal
            }
            obj.insert(seg.clone(), Value::Object(Default::default()));
        }
        current = obj.get_mut(seg).expect("key was just ensured present");
    }
    match current.as_object_mut() {
        Some(obj) => {
            obj.insert(last.clone(), value);
            true
        }
        None => false,
    }
}

/// Delete the value at `segments` inside `root`. Always leaves the path
/// absent; false only when `segments` is empty.
pub fn delete_within(root: &mut Value, segments: &[String]) -> bool {
    let Some((last, parents)) = segments.split_last() else { return false; };
    let mut current = root;
    for seg in parents {
        match current.as_object_mut().and_then(|o| o.get_mut(seg)) {
            Some(v) => current = v,
            None => return true, // parent already absent → path is absent
        }
    }
    if let Some(obj) = current.as_object_mut() {
        obj.remove(last);
    }
    true
}
