//! Additive typed keyframe payloads (ADR D-003).
//!
//! This is the single owner of the typed value model. `Keyframe.value: f64`
//! in `snapshot.rs` remains the scalar projection for legacy consumers; the
//! payload defined here is authoritative when present. Unknown payloads are
//! preserved verbatim so a save never destroys data this reader cannot parse.

use serde::{Deserialize, Serialize};

/// Typed keyframe value, additive on top of `Keyframe.value: f64` (ADR D-003).
///
/// When present this is AUTHORITATIVE. `value` is only a scalar projection for
/// legacy consumers and must never substitute for a typed payload. `Unknown`
/// keeps an unrecognised payload byte-for-byte so a save never destroys data
/// this reader cannot interpret.
///
/// Wire shape: `{ "type": "color", "data": [ ... ] }`.
#[derive(Debug, Clone, PartialEq)]
pub enum TypedKeyValue {
    Number(f64),
    Vec2([f64; 2]),
    Vec3([f64; 3]),
    /// RGBA in 0..1. Alpha is always stored, even when fully opaque.
    Color([f64; 4]),
    Bool(bool),
    Choice(u32),
    Text(String),
    Curve(Vec<[f64; 2]>),
    Path(Vec<TypedPathPoint>),
    /// Forward compatibility: preserve, never discard or coerce.
    Unknown(serde_json::Value),
}

impl TypedKeyValue {
    /// Decode a typed payload from its wire object. An unknown type OR a known
    /// type with malformed data becomes `Unknown(raw)`: the original bytes are
    /// retained for the next save instead of being rejected or coerced to zero.
    pub fn from_wire_value(raw: serde_json::Value) -> Self {
        use serde_json::Value as J;
        let kind = raw.get("type").and_then(J::as_str).unwrap_or("");
        let data = raw.get("data").cloned().unwrap_or(J::Null);
        let numbers = |n: usize| -> Option<Vec<f64>> {
            let arr = data.as_array()?;
            if arr.len() != n || !arr.iter().all(J::is_number) {
                return None;
            }
            arr.iter().map(|v| v.as_f64()).collect()
        };
        let result = match kind {
            "number" => data.as_f64().map(Self::Number),
            "vec2" => numbers(2).and_then(|v| Some(Self::Vec2([v[0], v[1]]))),
            "vec3" => numbers(3).and_then(|v| Some(Self::Vec3([v[0], v[1], v[2]]))),
            "color" => numbers(4).and_then(|v| Some(Self::Color([v[0], v[1], v[2], v[3]]))),
            "bool" => data.as_bool().map(Self::Bool),
            "choice" => data.as_u64().and_then(|v| u32::try_from(v).ok()).map(Self::Choice),
            "text" => data.as_str().map(|s| Self::Text(s.to_string())),
            "curve" => data.as_array().and_then(|arr| {
                arr.iter()
                    .map(|p| {
                        let pair = p.as_array()?;
                        if pair.len() != 2 || !pair.iter().all(J::is_number) {
                            return None;
                        }
                        Some([pair[0].as_f64()?, pair[1].as_f64()?])
                    })
                    .collect::<Option<Vec<[f64; 2]>>>()
                    .map(Self::Curve)
            }),
            "path" => serde_json::from_value::<Vec<TypedPathPoint>>(data)
                .ok()
                .map(Self::Path),
            // Preserve the WHOLE wire object: re-saving must not rewrite a
            // future writer's type tag into our own "unknown" spelling.
            "unknown" => Some(Self::Unknown(raw.clone())),
            _ => None,
        };
        result.unwrap_or(Self::Unknown(raw))
    }
}

impl Serialize for TypedKeyValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        if let Self::Unknown(raw) = self {
            // A wire-originated unknown carries its whole original object,
            // including a future writer's type tag. Re-emit it verbatim.
            if raw.get("type").and_then(serde_json::Value::as_str).is_some() {
                return raw.serialize(serializer);
            }
            // A producer-originated unsupported value is wrapped exactly like
            // the TypeScript writer wraps it: { type: "unknown", data: ... }.
            let mut map = serializer.serialize_map(Some(2))?;
            map.serialize_entry("type", "unknown")?;
            map.serialize_entry("data", raw)?;
            return map.end();
        }
        let (kind, data) = match self {
            Self::Number(v) => ("number", serde_json::json!(v)),
            Self::Vec2(v) => ("vec2", serde_json::json!(v)),
            Self::Vec3(v) => ("vec3", serde_json::json!(v)),
            Self::Color(v) => ("color", serde_json::json!(v)),
            Self::Bool(v) => ("bool", serde_json::json!(v)),
            Self::Choice(v) => ("choice", serde_json::json!(v)),
            Self::Text(v) => ("text", serde_json::json!(v)),
            Self::Curve(v) => ("curve", serde_json::json!(v)),
            Self::Path(v) => ("path", serde_json::json!(v)),
            Self::Unknown(_) => unreachable!("handled above"),
        };
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("type", kind)?;
        map.serialize_entry("data", &data)?;
        map.end()
    }
}

impl<'de> Deserialize<'de> for TypedKeyValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = serde_json::Value::deserialize(deserializer)?;
        Ok(Self::from_wire_value(raw))
    }
}

/// A single structured path point used by `TypedKeyValue::Path`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypedPathPoint {
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_handle: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_handle: Option<[f64; 2]>,
}
