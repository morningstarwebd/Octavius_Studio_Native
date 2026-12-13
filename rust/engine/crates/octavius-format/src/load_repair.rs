//! Batch 4 (D6 + D10) decode-time sequence-settings normalization.
//!
//! The policy table lives in the doc comment on
//! `normalize_sequence_settings_on_load` below; the TypeScript mirror is
//! `settings/load-sequence-repair.ts`. Kept in its own module so the
//! format crate root stays focused on envelope/decode dispatch.

use super::{FormatError, LoadRepair};
use serde_json::Value;

/// Batch 4 (D6 + D10) load policy for sequence settings — the Rust half.
/// Mirrors `settings/load-sequence-repair.ts` exactly:
///
/// - Canvas: a valid pair (positive ints, side ≤ 16,384, area ≤ 33,177,600)
///   is preserved verbatim; anything else is replaced AS A PAIR with the
///   canonical portrait fallback 1080×1920, ledgered.
/// - FPS/timebase: both valid + consistent (|fps − num/den| ≤ 0.0005) are
///   preserved (a non-canonical pair is gcd-reduced, ledgered); fps-only
///   valid derives the timebase; timebase-only valid derives fps; BOTH
///   invalid or CONTRADICTORY rejects the load by name — never a silent
///   default, never a guess.
/// - Pixel aspect: absent/null = square (untouched); valid pairs are
///   gcd-canonicalized; any other present value repairs to square 1:1.
///
/// Runs on the raw JSON BEFORE typed deserialization so missing/invalid
/// fields are repairable here instead of failing serde generically.
/// Applied only at file decode, never to VCS snapshot bytes (the D5
/// precedent) — historical snapshots stay byte-identical.
pub(crate) fn normalize_sequence_settings_on_load(doc: &mut Value) -> Result<Vec<LoadRepair>, FormatError> {
    const FALLBACK_W: u64 = 1080;
    const FALLBACK_H: u64 = 1920;
    const MAX_SIDE: i64 = 16_384;
    const MAX_PIXELS: i64 = 33_177_600;
    const MAX_FPS: f64 = 1_000.0;
    const MAX_PAR: i64 = 1_000;
    const TOLERANCE: f64 = 0.0005;

    fn json_int(v: &Value) -> Option<i64> {
        if let Some(u) = v.as_u64() {
            return i64::try_from(u).ok();
        }
        if let Some(i) = v.as_i64() {
            return Some(i);
        }
        let f = v.as_f64()?;
        if f.is_finite() && f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
            return Some(f as i64);
        }
        None
    }

    fn repr(v: Option<&Value>) -> String {
        match v {
            None => "missing".to_string(),
            Some(v) if v.is_null() => "null".to_string(),
            Some(v) => v.to_string(),
        }
    }

    fn valid_fps(v: Option<&Value>) -> Option<f64> {
        let f = v.and_then(|v| v.as_f64())?;
        (f.is_finite() && f > 0.0 && f <= MAX_FPS).then_some(f)
    }

    struct Timebase {
        raw_num: u32,
        raw_den: u32,
        can_num: u32,
        can_den: u32,
        value: f64,
    }

    fn valid_timebase(v: Option<&Value>) -> Option<Timebase> {
        let obj = v.and_then(|v| v.as_object())?;
        let num = json_int(obj.get("num")?)?;
        let den = json_int(obj.get("den")?)?;
        if num <= 0 || den <= 0 {
            return None;
        }
        let raw_num = u32::try_from(num).ok()?;
        let raw_den = u32::try_from(den).ok()?;
        let value = raw_num as f64 / raw_den as f64;
        if !value.is_finite() || value <= 0.0 || value > MAX_FPS {
            return None;
        }
        let g = octavius_core::timebase::gcd_u32(raw_num, raw_den);
        Some(Timebase {
            raw_num,
            raw_den,
            can_num: raw_num / g,
            can_den: raw_den / g,
            value,
        })
    }

    fn valid_canvas(v: Option<&Value>) -> bool {
        let Some(obj) = v.and_then(|v| v.as_object()) else {
            return false;
        };
        let (Some(w), Some(h)) = (
            obj.get("width").and_then(json_int),
            obj.get("height").and_then(json_int),
        ) else {
            return false;
        };
        w > 0
            && h > 0
            && w <= MAX_SIDE
            && h <= MAX_SIDE
            && w.saturating_mul(h) <= MAX_PIXELS
    }

    let seqs = match doc
        .get_mut("sequences")
        .and_then(|v| v.as_object_mut())
    {
        Some(seqs) => seqs,
        None => match doc
            .get_mut("project")
            .and_then(|p| p.get_mut("sequences"))
            .and_then(|v| v.as_object_mut())
        {
            Some(seqs) => seqs,
            None => return Ok(Vec::new()),
        },
    };

    let mut ids: Vec<String> = seqs.keys().cloned().collect();
    ids.sort();
    let mut repairs: Vec<LoadRepair> = Vec::new();

    for id in ids {
        let seq_val = seqs.get_mut(&id).expect("id from keys");
        let Some(obj) = seq_val.as_object_mut() else {
            return Err(FormatError::InvalidSequenceSettings {
                sequence_id: id,
                reason: format!("entry is not an object ({seq_val}); load refused"),
            });
        };

        // ── Canvas: one coherent pair ──────────────────────────────────
        if !valid_canvas(obj.get("canvas")) {
            let original = repr(obj.get("canvas"));
            obj.insert(
                "canvas".to_string(),
                serde_json::json!({ "width": FALLBACK_W, "height": FALLBACK_H }),
            );
            repairs.push(LoadRepair {
                sequence_id: id.clone(),
                field: "canvas".to_string(),
                original,
                repaired: "1080×1920".to_string(),
                reason: "canvas missing or invalid; replaced as a pair with the canonical portrait fallback".to_string(),
            });
        }

        // ── FPS ↔ timebase ─────────────────────────────────────────────
        let fps = valid_fps(obj.get("fps"));
        let tb = valid_timebase(obj.get("timebase"));
        match (fps, &tb) {
            (Some(fps), Some(tb)) => {
                if (fps - tb.value).abs() > TOLERANCE {
                    return Err(FormatError::InvalidSequenceSettings {
                        sequence_id: id,
                        reason: format!(
                            "fps {fps} contradicts timebase {}/{} ({}); load refused — refusing to guess which rate is authoritative",
                            tb.raw_num, tb.raw_den, tb.value
                        ),
                    });
                }
                if tb.can_num != tb.raw_num || tb.can_den != tb.raw_den {
                    let original = repr(obj.get("timebase"));
                    obj.insert(
                        "timebase".to_string(),
                        serde_json::json!({ "num": tb.can_num, "den": tb.can_den }),
                    );
                    repairs.push(LoadRepair {
                        sequence_id: id.clone(),
                        field: "timebase".to_string(),
                        original,
                        repaired: format!("{}/{}", tb.can_num, tb.can_den),
                        reason: "canonicalized to lowest terms".to_string(),
                    });
                }
            }
            (Some(fps), None) => {
                let had_key = obj.contains_key("timebase");
                let original = repr(obj.get("timebase"));
                let derived = octavius_core::time::FrameRate::from_f64(fps);
                let (num, den) = (
                    u32::try_from(derived.num).unwrap_or(30),
                    u32::try_from(derived.den).unwrap_or(1),
                );
                obj.insert(
                    "timebase".to_string(),
                    serde_json::json!({ "num": num, "den": den }),
                );
                repairs.push(LoadRepair {
                    sequence_id: id.clone(),
                    field: "timebase".to_string(),
                    original,
                    repaired: format!("{num}/{den}"),
                    reason: if had_key {
                        "timebase invalid; derived from fps".to_string()
                    } else {
                        "timebase missing; derived from fps".to_string()
                    },
                });
            }
            (None, Some(tb)) => {
                let original = repr(obj.get("fps"));
                obj.insert("fps".to_string(), Value::from(tb.value));
                repairs.push(LoadRepair {
                    sequence_id: id.clone(),
                    field: "fps".to_string(),
                    original,
                    repaired: tb.value.to_string(),
                    reason: "fps invalid or missing; derived from timebase".to_string(),
                });
                if tb.can_num != tb.raw_num || tb.can_den != tb.raw_den {
                    let original = repr(obj.get("timebase"));
                    obj.insert(
                        "timebase".to_string(),
                        serde_json::json!({ "num": tb.can_num, "den": tb.can_den }),
                    );
                    repairs.push(LoadRepair {
                        sequence_id: id.clone(),
                        field: "timebase".to_string(),
                        original,
                        repaired: format!("{}/{}", tb.can_num, tb.can_den),
                        reason: "canonicalized to lowest terms".to_string(),
                    });
                }
            }
            (None, None) => {
                return Err(FormatError::InvalidSequenceSettings {
                    sequence_id: id,
                    reason: format!(
                        "both fps ({}) and timebase ({}) are invalid or missing; load refused — no silent default rate substituted",
                        repr(obj.get("fps")),
                        repr(obj.get("timebase"))
                    ),
                });
            }
        }

        // ── Pixel aspect (absent/null = square, untouched) ────────────
        let par = obj.get("pixelAspect").cloned();
        if let Some(par_val) = par.filter(|v| !v.is_null()) {
            let ints = par_val.as_object().and_then(|o| {
                let num = o.get("num").and_then(json_int)?;
                let den = o.get("den").and_then(json_int)?;
                Some((num, den))
            });
            match ints {
                Some((num, den))
                    if num > 0
                        && den > 0
                        && num <= MAX_PAR
                        && den <= MAX_PAR =>
                {
                    let (num, den) = (num as u32, den as u32);
                    let g = octavius_core::timebase::gcd_u32(num, den);
                    if num / g != num || den / g != den {
                        obj.insert(
                            "pixelAspect".to_string(),
                            serde_json::json!({ "num": num / g, "den": den / g }),
                        );
                        repairs.push(LoadRepair {
                            sequence_id: id.clone(),
                            field: "pixelAspect".to_string(),
                            original: par_val.to_string(),
                            repaired: format!("{}:{}", num / g, den / g),
                            reason: "canonicalized to lowest terms".to_string(),
                        });
                    }
                }
                _ => {
                    obj.insert(
                        "pixelAspect".to_string(),
                        serde_json::json!({ "num": 1, "den": 1 }),
                    );
                    repairs.push(LoadRepair {
                        sequence_id: id.clone(),
                        field: "pixelAspect".to_string(),
                        original: par_val.to_string(),
                        repaired: "1:1".to_string(),
                        reason: "pixel aspect invalid; replaced with square pixels".to_string(),
                    });
                }
            }
        }
    }

    Ok(repairs)
}
