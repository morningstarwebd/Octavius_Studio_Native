//! Stage-output comparison: first-divergence JSON diff and pixel-accurate RGBA
//! diff. Raw RGBA buffers are always compared before any PNG encoding so the
//! PNG pipeline can never mask a pixel difference.

use serde_json::Value;

/// First difference between two JSON values, located by path.
#[derive(Debug, Clone)]
pub struct JsonDiff {
    pub path: String,
    pub expected: Option<Value>,
    pub actual: Option<Value>,
}

/// Recursively locate the first leaf at which `actual` differs from `expected`.
pub fn diff_json(expected: &Value, actual: &Value) -> Option<JsonDiff> {
    diff_json_at(expected, actual, "$")
}

fn diff_json_at(expected: &Value, actual: &Value, path: &str) -> Option<JsonDiff> {
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => {
            // Recurse into all keys of both objects (union, but walk `e` order
            // first to surface expected-missing keys deterministically).
            let mut keys: Vec<&String> = e.keys().collect();
            for k in a.keys() {
                if !e.contains_key(k) {
                    keys.push(k);
                }
            }
            for key in keys {
                let child_path = format!("{path}.{key}");
                match (e.get(key), a.get(key)) {
                    (Some(ev), Some(av)) => {
                        if let Some(d) = diff_json_at(ev, av, &child_path) {
                            return Some(d);
                        }
                    }
                    (Some(ev), None) => {
                        return Some(JsonDiff {
                            path: child_path,
                            expected: Some(ev.clone()),
                            actual: None,
                        });
                    }
                    (None, Some(av)) => {
                        return Some(JsonDiff {
                            path: child_path,
                            expected: None,
                            actual: Some(av.clone()),
                        });
                    }
                    (None, None) => {}
                }
            }
            None
        }
        (Value::Array(e), Value::Array(a)) => {
            let n = e.len().max(a.len());
            for i in 0..n {
                let child_path = format!("{path}[{i}]");
                match (e.get(i), a.get(i)) {
                    (Some(ev), Some(av)) => {
                        if let Some(d) = diff_json_at(ev, av, &child_path) {
                            return Some(d);
                        }
                    }
                    (Some(ev), None) => {
                        return Some(JsonDiff {
                            path: child_path,
                            expected: Some(ev.clone()),
                            actual: None,
                        });
                    }
                    (None, Some(av)) => {
                        return Some(JsonDiff {
                            path: child_path,
                            expected: None,
                            actual: Some(av.clone()),
                        });
                    }
                    (None, None) => {}
                }
            }
            None
        }
        (e, a) => {
            if e == a {
                None
            } else {
                Some(JsonDiff {
                    path: path.to_string(),
                    expected: Some(e.clone()),
                    actual: Some(a.clone()),
                })
            }
        }
    }
}

/// Result of a raw-RGBA pixel comparison.
#[derive(Debug, Clone)]
pub struct RgbaDiff {
    pub width: u32,
    pub height: u32,
    pub total_pixels: u64,
    pub diff_pixels: u64,
    /// Fraction of differing pixels in [0, 1].
    pub frac: f64,
    /// Maximum per-channel absolute delta observed.
    pub max_delta: u8,
    /// First differing pixel (by row-major scan).
    pub first_x: u32,
    pub first_y: u32,
}

impl RgbaDiff {
    pub fn passed(&self, tolerance: f64) -> bool {
        self.frac <= tolerance
    }
}

/// Diff two tightly-packed RGBA buffers of identical dimensions.
/// Returns `None` when sizes are incompatible (caller should treat as skipped).
pub fn diff_rgba(a: &[u8], b: &[u8], width: u32, height: u32) -> Option<RgbaDiff> {
    let expected = width as usize * height as usize * 4;
    if a.len() != expected || b.len() != expected {
        return None;
    }

    let total_pixels = width as u64 * height as u64;
    let mut diff_pixels: u64 = 0;
    let mut max_delta: u8 = 0;
    let mut first_x: u32 = 0;
    let mut first_y: u32 = 0;
    let mut found_first = false;

    for y in 0..height as usize {
        for x in 0..width as usize {
            let idx = (y * width as usize + x) * 4;
            let (ra, ga, ba, aa) = (a[idx], a[idx + 1], a[idx + 2], a[idx + 3]);
            let (rb, gb, bb, ab) = (b[idx], b[idx + 1], b[idx + 2], b[idx + 3]);
            let d = ra
                .abs_diff(rb)
                .max(ga.abs_diff(gb))
                .max(ba.abs_diff(bb))
                .max(aa.abs_diff(ab));
            if d > 0 {
                diff_pixels += 1;
                max_delta = max_delta.max(d);
                if !found_first {
                    found_first = true;
                    first_x = x as u32;
                    first_y = y as u32;
                }
            }
        }
    }

    Some(RgbaDiff {
        width,
        height,
        total_pixels,
        diff_pixels,
        frac: diff_pixels as f64 / total_pixels as f64,
        max_delta,
        first_x,
        first_y,
    })
}

/// Alpha-channel statistics for one RGBA stage buffer (Phase F3): the minimal
/// deterministic summary a forensic run needs to answer "did this stage paint
/// anything, and where" without eyeballing a PNG. All fields are exact integers
/// except `coverage`, which is `nonzero_alpha_pixels / total_pixels`.
#[derive(Debug, Clone, PartialEq)]
pub struct AlphaStats {
    pub width: u32,
    pub height: u32,
    pub total_pixels: u64,
    /// Pixels with alpha > 0 (anything the stage painted at all).
    pub nonzero_alpha_pixels: u64,
    /// Pixels with alpha == 255 (fully opaque content).
    pub opaque_pixels: u64,
    /// 0 < alpha < 255 (antialiased/soft content).
    pub partial_alpha_pixels: u64,
    /// Fraction of pixels with alpha > 0, in [0, 1].
    pub coverage: f64,
    /// Axis-aligned bounding box of all alpha>0 pixels; `None` when the
    /// buffer is fully transparent.
    pub bbox: Option<(u32, u32, u32, u32)>,
}

impl AlphaStats {
    /// True when the stage painted anything at all.
    pub fn is_empty(&self) -> bool {
        self.nonzero_alpha_pixels == 0
    }
}

/// Compute `AlphaStats` for a tightly-packed RGBA buffer. Returns `None` when
/// the buffer length does not match `width*height*4` (caller: treat as skipped).
pub fn alpha_stats(rgba: &[u8], width: u32, height: u32) -> Option<AlphaStats> {
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return None;
    }

    let total_pixels = width as u64 * height as u64;
    let mut nonzero: u64 = 0;
    let mut opaque: u64 = 0;
    let mut partial: u64 = 0;
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0u32;
    let mut max_y = 0u32;

    for y in 0..height {
        for x in 0..width {
            let a = rgba[((y * width + x) as usize) * 4 + 3];
            if a == 0 {
                continue;
            }
            nonzero += 1;
            if a == 255 {
                opaque += 1;
            } else {
                partial += 1;
            }
            if x < min_x {
                min_x = x;
            }
            if x > max_x {
                max_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if y > max_y {
                max_y = y;
            }
        }
    }

    let bbox = if nonzero == 0 {
        None
    } else {
        Some((min_x, min_y, max_x, max_y))
    };
    Some(AlphaStats {
        width,
        height,
        total_pixels,
        nonzero_alpha_pixels: nonzero,
        opaque_pixels: opaque,
        partial_alpha_pixels: partial,
        coverage: if total_pixels == 0 {
            0.0
        } else {
            nonzero as f64 / total_pixels as f64
        },
        bbox,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_diff_finds_path() {
        let e = serde_json::json!({"a": {"b": 1}, "c": [1, 2]});
        let a = serde_json::json!({"a": {"b": 2}, "c": [1, 2]});
        let d = diff_json(&e, &a).expect("should differ");
        assert_eq!(d.path, "$.a.b");
        assert_eq!(d.expected, Some(serde_json::json!(1)));
        assert_eq!(d.actual, Some(serde_json::json!(2)));
    }

    #[test]
    fn json_diff_missing_key() {
        let e = serde_json::json!({"a": 1, "b": 2});
        let a = serde_json::json!({"a": 1});
        let d = diff_json(&e, &a).expect("should differ");
        assert_eq!(d.path, "$.b");
        assert_eq!(d.actual, None);
    }

    #[test]
    fn json_diff_equal() {
        let e = serde_json::json!({"a": [1, 2, {"k": 3}]});
        let a = serde_json::json!({"a": [1, 2, {"k": 3}]});
        assert!(diff_json(&e, &a).is_none());
    }

    #[test]
    fn rgba_diff_counts_and_first_pixel() {
        let w = 4u32;
        let h = 2u32;
        let a = vec![0u8; (w * h * 4) as usize];
        let mut b = vec![0u8; (w * h * 4) as usize];
        // mutate pixel (1, 0)
        let idx = 1 * 4;
        b[idx] = 10;
        // mutate pixel (3, 1)
        let idx2 = (1 * w as usize + 3) * 4;
        b[idx2 + 2] = 255;
        let d = diff_rgba(&a, &b, w, h).expect("compatible");
        assert_eq!(d.diff_pixels, 2);
        assert_eq!(d.first_x, 1);
        assert_eq!(d.first_y, 0);
        assert_eq!(d.max_delta, 255);
        assert!((d.frac - 2.0 / 8.0).abs() < 1e-9);
    }

    #[test]
    fn rgba_diff_size_mismatch_is_none() {
        assert!(diff_rgba(&vec![0u8; 4], &vec![0u8; 8], 1, 1).is_none());
    }

    #[test]
    fn alpha_stats_empty_buffer_has_no_paint() {
        let s = alpha_stats(&vec![0u8; 4 * 4 * 4], 4, 4).expect("compatible");
        assert!(s.is_empty());
        assert_eq!(s.nonzero_alpha_pixels, 0);
        assert_eq!(s.coverage, 0.0);
        assert_eq!(s.bbox, None);
    }

    #[test]
    fn alpha_stats_counts_opaque_partial_and_bbox() {
        // 4x2 buffer: one opaque pixel at (1,0), one semi at (2,1).
        let w = 4u32;
        let h = 2u32;
        let mut b = vec![0u8; (w * h * 4) as usize];
        let i1 = (0 * w as usize + 1) * 4;
        b[i1 + 3] = 255; // opaque at (1,0)
        b[i1] = 255;
        let i2 = (1 * w as usize + 2) * 4;
        b[i2 + 3] = 128; // semi at (2,1)
        b[i2] = 200;
        let s = alpha_stats(&b, w, h).expect("compatible");
        assert!(!s.is_empty());
        assert_eq!(s.nonzero_alpha_pixels, 2);
        assert_eq!(s.opaque_pixels, 1);
        assert_eq!(s.partial_alpha_pixels, 1);
        assert!((s.coverage - 2.0 / 8.0).abs() < 1e-9);
        assert_eq!(s.bbox, Some((1, 0, 2, 1)));
    }

    #[test]
    fn alpha_stats_size_mismatch_is_none() {
        assert!(alpha_stats(&vec![0u8; 4], 2, 2).is_none());
    }
}
