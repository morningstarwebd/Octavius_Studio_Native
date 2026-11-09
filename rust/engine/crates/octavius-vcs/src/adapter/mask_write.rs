//! Strict rotoscope-provenance writer for `MaskAdapter::write`.
//!
//! Malformed shapes are rejected with `MalformedProject` — never silently
//! coerced (F-14). Presence semantics: explicit JSON null clears the optional
//! field; non-string scalars and non-integer matte versions are errors.

use crate::adapter::error::AdapterError;
use octavius_core::model::Clip;
use serde_json::Value;

fn malformed(clip_id: &str, field: &str, got: &Value) -> AdapterError {
    AdapterError::MalformedProject {
        subsystem: "mask".into(),
        details: format!(
            "clip '{}' rotoscope field '{}' has an unsupported value: {}",
            clip_id, field, got
        ),
    }
}

fn req_str_or_null(x: &Value, clip_id: &str, field: &str) -> Result<Option<String>, AdapterError> {
    match x {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.clone())),
        other => Err(malformed(clip_id, field, other)),
    }
}

fn req_bool(x: &Value, clip_id: &str, field: &str) -> Result<bool, AdapterError> {
    match x {
        Value::Bool(b) => Ok(*b),
        other => Err(malformed(clip_id, field, other)),
    }
}

/// Apply the `rotoscope` sub-bag to the clip, failing closed on any malformed
/// value. `is_rotoscope_subject` is a required bool (the Clip field is not
/// optional); string fields accept explicit null to clear.
pub(crate) fn apply_rotoscope(clip: &mut Clip, v: &Value, clip_id: &str) -> Result<(), AdapterError> {
    if v.get("is_rotoscope_subject").is_some() {
        clip.is_rotoscope_subject = req_bool(&v["is_rotoscope_subject"], clip_id, "is_rotoscope_subject")?;
    }
    if let Some(x) = v.get("rotoscope_source_track_id") {
        clip.rotoscope_source_track_id = req_str_or_null(x, clip_id, "rotoscope_source_track_id")?;
    }
    if let Some(x) = v.get("rotoscope_matte_set_id") {
        clip.rotoscope_matte_set_id = req_str_or_null(x, clip_id, "rotoscope_matte_set_id")?;
    }
    if let Some(x) = v.get("rotoscope_matte_version") {
        clip.rotoscope_matte_version = match x {
            Value::Null => None,
            Value::Number(n) => {
                let f = n.as_f64().unwrap_or(f64::NAN);
                if f.is_finite() && f >= 0.0 && f <= u64::MAX as f64 && f.fract() == 0.0 {
                    Some(f as u64)
                } else {
                    return Err(malformed(clip_id, "rotoscope_matte_version", x));
                }
            }
            other => return Err(malformed(clip_id, "rotoscope_matte_version", other)),
        };
    }
    if let Some(x) = v.get("rotoscope_matte_quality") {
        clip.rotoscope_matte_quality = req_str_or_null(x, clip_id, "rotoscope_matte_quality")?;
    }
    Ok(())
}
