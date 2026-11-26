//! Vendored FilmCraft temporal effects — donor `crates/render/src/vfx/temporal.rs`.
//!
//! Effects that look at other frames: Posterize Time and Echo, plus the
//! Frame Blend helper used by time remapping (the donor's blending behaviour
//! behind its "optical flow" label — adopted as honest frame blending).
//!
//! Donor source: `temporal.rs::posterize_time` (lines 14-25),
//! `temporal.rs::echo` (27-46) and `temporal.rs::combine_echoes` (49-117).
//! Ported to Octavius's buffer conventions (sRGB u8 straight-alpha) through
//! the same load/store linear-premultiplied bridge the other vendor modules
//! use. The donor's `FxEnv::frame(dt)` neighbour-frame access is realized by
//! the renderer's `TemporalFrameEnv` (lib.rs), which owns decode caching and
//! preceding-effect re-application; this module stays a pure pixel/math layer.

/// Donor `posterize_time` quantization (temporal.rs:17-19): the clip shows a
/// new frame only at the effect's frame rate.
///
/// `t` is clip-local seconds, `rate` the Posterize Time frame rate (fps).
/// Returns the quantized clip-local time `q = floor(t·rate + 1e-6)/rate`.
/// The caller re-seeks the source to this time (see `posterize_seek_ms`).
pub fn posterize_quantized_seconds(t: f64, rate: f64) -> f64 {
    let rate = rate.max(0.01);
    (t * rate + 1e-6).floor() / rate
}

/// Convert the donor's quantized clip-local seconds into a SOURCE seek offset:
/// the donor fetches the frame at `dt = q - t` clip-local seconds away. With
/// a linear source mapping (static speed) the same dt applies in source ms.
/// Returns the delta in milliseconds to add to the current source seek time.
pub fn posterize_seek_delta_ms(t_seconds: f64, rate: f64) -> f64 {
    let q = posterize_quantized_seconds(t_seconds, rate);
    (q - t_seconds) * 1000.0
}

/// Echo operator — donor `ECHO_OPERATORS` (project/src/effect/vfx.rs:26):
/// Add, Maximum, Minimum, Screen, Composite In Back, Composite In Front, Blend.
pub const ECHO_OPERATORS: &[&str] = &[
    "Add",
    "Maximum",
    "Minimum",
    "Screen",
    "Composite In Back",
    "Composite In Front",
    "Blend",
];

/// Map an echo operator select value to the donor's numeric `op` code
/// (donor `chv(e, "operator")` yields the choice index; Octavius stores the
/// string). Unknown values fall back to Add (0).
pub fn echo_operator_index(op: &str) -> u32 {
    ECHO_OPERATORS
        .iter()
        .position(|&o| o == op)
        .map(|i| i as u32)
        .unwrap_or(0)
}

/// Donor `over` compositing helper (`vfx/mod.rs:265-272`): premultiplied
/// `src` over premultiplied `dst`. `dst` is updated in place.
///
/// THE DONOR'S FORMULA, VERBATIM:
/// ```text
/// /// Premultiplied `src` over premultiplied `dst`.
/// pub(crate) fn over(dst: &mut [f32], src: [f32; 4]) {
///     let k = 1.0 - src[3];
///     for c in 0..4 { dst[c] = src[c] + dst[c] * k; }
/// }
/// ```
///
/// This was previously a STRAIGHT-alpha over (`out_a = a + da*(1-a)` then
/// divide by `out_a`). That is the wrong operator for this data: the caller
/// loads every layer into linear PREMULTIPLIED space (`load_linear_premult`),
/// where the colour channels already carry the alpha factor. Multiplying by
/// the alpha a second time (and dividing by an out-alpha) is the classic
/// double-premultiply bug: it darkened every composite and made the result
/// depend on how many layers were stacked.
fn over(dst: &mut [f32; 4], src: [f32; 4]) {
    let k = 1.0 - src[3];
    for c in 0..4 {
        dst[c] = src[c] + dst[c] * k;
    }
}

/// One echo layer: frame pixels (RGBA u8 straight alpha) + intensity weight.
pub struct EchoLayer<'a> {
    pub pixels: &'a [u8],
    pub weight: f32,
}

/// Donor `combine_echoes` (temporal.rs:49-117) over Octavius buffers.
///
/// `layers[0]` is the current frame; earlier/later echoes follow with their
/// `start * decay^k` weights. All layers must share the current frame's
/// dimensions (the caller fetches same-sized frames). Output replaces
/// `out` (RGBA u8, straight alpha).
pub fn combine_echoes(out: &mut [u8], layers: &[EchoLayer<'_>], op: u32) {
    if layers.is_empty() || out.is_empty() {
        return;
    }
    // Load everything to linear premultiplied space (the donor works there;
    // our bridge keeps the other vendor kernels bit-consistent with it).
    let loaded: Vec<Vec<f32>> = layers
        .iter()
        .map(|l| {
            let mut lin = load_linear_premult(l.pixels);
            for px in lin.chunks_exact_mut(4) {
                px[0] *= l.weight;
                px[1] *= l.weight;
                px[2] *= l.weight;
                px[3] *= l.weight;
            }
            lin
        })
        .collect();
    let wsum: f32 = layers.iter().map(|l| l.weight).sum::<f32>().max(1e-6);
    let mut acc_lin = load_linear_premult(out);
    let n = acc_lin.len() / 4;

    for acc in 0..n {
        let get = |li: usize| -> [f32; 4] {
            let b = &loaded[li][acc * 4..acc * 4 + 4];
            [b[0], b[1], b[2], b[3]]
        };
        let mut v = match op {
            2 => [f32::INFINITY; 4],
            3 => [1.0; 4],
            _ => [0.0; 4],
        };
        match op {
            4 => {
                // composite in back: the current frame in front, older echoes behind
                for li in (0..loaded.len()).rev() {
                    over(&mut v, get(li));
                }
            }
            5 => {
                // composite in front: echoes over the current frame
                for li in 0..loaded.len() {
                    over(&mut v, get(li));
                }
            }
            _ => {
                for li in 0..loaded.len() {
                    let p = get(li);
                    for k in 0..4 {
                        v[k] = match op {
                            1 => v[k].max(p[k]),
                            2 => v[k].min(p[k]),
                            3 => v[k] * (1.0 - p[k].min(1.0)),
                            6 => v[k] + p[k] / wsum,
                            _ => v[k] + p[k],
                        };
                    }
                }
                if op == 3 {
                    v = v.map(|x| 1.0 - x);
                }
            }
        }
        if op == 0 {
            v[3] = v[3].min(1.0);
        }
        for k in 0..4 {
            v[k] = if v[k].is_finite() { v[k].max(0.0) } else { 0.0 };
        }
        let dst = &mut acc_lin[acc * 4..acc * 4 + 4];
        dst.copy_from_slice(&v);
    }
    store_linear_premult(out, &acc_lin);
}

/// Frame Blend (time-remapping neighbourhood blend). Blends `cur` toward
/// `neighbor` by `w` (0..1): `out = cur·(1−w) + neighbor·w`, per channel in
/// linear light. This is the donor's frame-blend temporal interpolation
/// (`temporal.rs` header: the donor path labelled "optical flow" is frame
/// blending — adopted here under its honest name).
pub fn blend_frames(out: &mut [u8], neighbor: &[u8], w: f32) {
    if out.len() != neighbor.len() || out.is_empty() {
        return;
    }
    let w = w.clamp(0.0, 1.0);
    if w <= 1e-6 {
        return;
    }
    let mut a = load_linear_premult(out);
    let b = load_linear_premult(neighbor);
    for (pa, pb) in a.chunks_exact_mut(4).zip(b.chunks_exact(4)) {
        for k in 0..4 {
            pa[k] = pa[k] * (1.0 - w) + pb[k] * w;
        }
    }
    store_linear_premult(out, &a);
}

// ── Linear-premultiplied bridge (same convention as lib.rs helpers) ────────

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn load_linear_premult(pixels: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(pixels.len() / 4 * 4);
    for p in pixels.chunks_exact(4) {
        let a = p[3] as f32 / 255.0;
        out.push(srgb_to_linear(p[0] as f32 / 255.0) * a);
        out.push(srgb_to_linear(p[1] as f32 / 255.0) * a);
        out.push(srgb_to_linear(p[2] as f32 / 255.0) * a);
        out.push(a);
    }
    out
}

/// FilmCraft Time Interpolation (`filmcraft-main/crates/render/src/lib.rs:583-603`),
/// expressed in milliseconds. Returns the later source-frame time and its
/// cross-fade weight, or `None` for nearest-frame sampling, an exact source
/// frame, 100 % speed, or an unknown source rate. The two non-sampling modes
/// share this path: the donor's Optical Flow is still a frame blend.
pub fn interpolation_blend(
    local_time_ms: f64,
    fps: f64,
    mode: ner_evaluation::types::TimeInterpolation,
    speed_changed: bool,
) -> Option<(f64, f32)> {
    use ner_evaluation::types::TimeInterpolation as Mode;
    if mode == Mode::FrameSampling || !speed_changed || fps <= 0.0 {
        return None;
    }
    let frame_ms = 1000.0 / fps;
    let frame_index = (local_time_ms / frame_ms).floor();
    let frame_start = frame_index * frame_ms;
    let frac = (local_time_ms - frame_start) / frame_ms;
    if frac <= 1e-6 {
        return None;
    }
    Some((frame_start + frame_ms, frac.clamp(0.0, 1.0) as f32))
}

fn store_linear_premult(pixels: &mut [u8], buf: &[f32]) {
    for (px, p) in pixels.chunks_exact_mut(4).zip(buf.chunks_exact(4)) {
        let a = p[3].clamp(0.0, 1.0);
        let un = |c: f32| {
            if a <= 1e-9 {
                0.0f32
            } else {
                (c / a).clamp(0.0, 1.0)
            }
        };
        px[0] = (linear_to_srgb(un(p[0])) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[1] = (linear_to_srgb(un(p[1])) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[2] = (linear_to_srgb(un(p[2])) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(r: u8, g: u8, b: u8, a: u8) -> Vec<u8> {
        vec![r, g, b, a]
    }

    #[test]
    fn posterize_quantization_follows_donor_floor() {
        // rate 12: t=0.042s → floor(0.504+1e-6)/12 = 0/12 = 0
        assert!((posterize_quantized_seconds(0.042, 12.0) - 0.0).abs() < 1e-9);
        // t=0.1s → floor(1.2)/12 = 1/12 ≈ 0.0833
        let q = posterize_quantized_seconds(0.1, 12.0);
        assert!((q - 1.0 / 12.0).abs() < 1e-9);
        // Seek delta for t=0.1: (1/12 − 0.1)·1000 ≈ −16.67 ms
        let d = posterize_seek_delta_ms(0.1, 12.0);
        assert!((d - (1.0 / 12.0 - 0.1) * 1000.0).abs() < 1e-6);
        // Zero rate clamps to the donor guard (max(0.01)).
        let q0 = posterize_quantized_seconds(0.5, 0.0);
        let expected0: f64 = ((0.5 * 0.01f64 + 1e-6f64).floor() / 0.01f64) as f64;
        assert!((q0 - expected0).abs() < 1e-9);
    }

    #[test]
    fn echo_operator_index_maps_all_donor_names() {
        assert_eq!(echo_operator_index("Add"), 0);
        assert_eq!(echo_operator_index("Maximum"), 1);
        assert_eq!(echo_operator_index("Minimum"), 2);
        assert_eq!(echo_operator_index("Screen"), 3);
        assert_eq!(echo_operator_index("Composite In Back"), 4);
        assert_eq!(echo_operator_index("Composite In Front"), 5);
        assert_eq!(echo_operator_index("Blend"), 6);
        assert_eq!(echo_operator_index("nonsense"), 0);
    }

    #[test]
    fn combine_add_sums_weights_and_clamps_alpha() {
        // Two opaque red layers at weight 1: Add gives 2× red clamped per
        // channel to the display range, alpha min(1+1, 1) = 1.
        let a = px(128, 0, 0, 255);
        let b = px(128, 0, 0, 255);
        let mut out = a.clone();
        combine_echoes(
            &mut out,
            &[
                EchoLayer {
                    pixels: &a,
                    weight: 1.0,
                },
                EchoLayer {
                    pixels: &b,
                    weight: 1.0,
                },
            ],
            0,
        );
        // 128/255 sRGB → linear ≈ 0.216; 2× ≈ 0.432 → back ≈ 180.
        assert!(out[0] > 160, "r = {}", out[0]);
        assert_eq!(out[1], 0);
        assert_eq!(out[3], 255);
    }

    #[test]
    fn combine_maximum_takes_per_channel_max() {
        let a = px(40, 0, 0, 255);
        let b = px(120, 0, 0, 255);
        let mut out = a.clone();
        combine_echoes(
            &mut out,
            &[
                EchoLayer {
                    pixels: &a,
                    weight: 1.0,
                },
                EchoLayer {
                    pixels: &b,
                    weight: 1.0,
                },
            ],
            1,
        );
        assert_eq!(out[0], 120);
    }

    #[test]
    fn combine_blend_normalizes_by_weight_sum() {
        // Blend (op 6) divides by the weight sum: two identical layers with
        // weights 1 and 0.5 average to the same colour.
        let a = px(100, 100, 100, 255);
        let b = px(100, 100, 100, 255);
        let mut out = a.clone();
        combine_echoes(
            &mut out,
            &[
                EchoLayer {
                    pixels: &a,
                    weight: 1.0,
                },
                EchoLayer {
                    pixels: &b,
                    weight: 0.5,
                },
            ],
            6,
        );
        assert!((out[0] as i32 - 100).abs() <= 2, "r = {}", out[0]);
    }

    #[test]
    fn composite_in_front_puts_echo_over_current() {
        // Opaque echo over the current frame → echo wins entirely.
        let cur = px(255, 0, 0, 255);
        let echo = px(0, 255, 0, 255);
        let mut out = cur.clone();
        combine_echoes(
            &mut out,
            &[
                EchoLayer {
                    pixels: &cur,
                    weight: 1.0,
                },
                EchoLayer {
                    pixels: &echo,
                    weight: 1.0,
                },
            ],
            5,
        );
        assert_eq!(out[1], 255, "echo green must win");
        assert_eq!(out[0], 0);
    }

    #[test]
    fn composite_in_back_keeps_current_in_front() {
        let cur = px(255, 0, 0, 255);
        let echo = px(0, 255, 0, 255);
        let mut out = cur.clone();
        combine_echoes(
            &mut out,
            &[
                EchoLayer {
                    pixels: &cur,
                    weight: 1.0,
                },
                EchoLayer {
                    pixels: &echo,
                    weight: 1.0,
                },
            ],
            4,
        );
        assert_eq!(out[0], 255, "current red must stay in front");
        assert_eq!(out[1], 0);
    }

    #[test]
    fn frame_blend_is_identity_at_zero_and_neighbor_at_one() {
        let a = px(255, 0, 0, 255);
        let b = px(0, 0, 255, 255);
        let mut out = a.clone();
        blend_frames(&mut out, &b, 0.0);
        assert_eq!(out[0], 255);
        let mut out = a.clone();
        blend_frames(&mut out, &b, 1.0);
        assert_eq!(out[2], 255, "full weight must be the neighbour");
        assert_eq!(out[0], 0);
        // Half blend of red/blue is a purple-ish midpoint.
        let mut out = a.clone();
        blend_frames(&mut out, &b, 0.5);
        assert!(out[0] > 40 && out[0] < 220 && out[2] > 40 && out[2] < 220);
    }

    #[test]
    fn interpolation_blend_matches_donor_half_frame_and_skips() {
        use ner_evaluation::types::TimeInterpolation as Mode;
        // 24 fps, 50 % speed: an odd timeline frame lands halfway between
        // source frames 15 and 16 — the donor test's exact scenario.
        let (next, w) = interpolation_blend(15.5 * (1000.0 / 24.0), 24.0, Mode::FrameBlending, true)
            .expect("half a source frame must blend");
        assert!((w - 0.5).abs() < 1e-6, "weight = {w}");
        assert!((next - 16.0 * (1000.0 / 24.0)).abs() < 1e-6, "next = {next}");
        // Optical Flow is donor parity: the same blend as Frame Blending.
        assert_eq!(
            interpolation_blend(15.5 * (1000.0 / 24.0), 24.0, Mode::OpticalFlow, true),
            Some((next, w))
        );
        // Sampling, 100 % speed, an exact source frame and an unknown rate
        // all leave the decoded frame untouched.
        assert!(interpolation_blend(15.5 * (1000.0 / 24.0), 24.0, Mode::FrameSampling, true).is_none());
        assert!(interpolation_blend(15.5 * (1000.0 / 24.0), 24.0, Mode::FrameBlending, false).is_none());
        assert!(interpolation_blend(16.0 * (1000.0 / 24.0), 24.0, Mode::FrameBlending, true).is_none());
        assert!(interpolation_blend(15.5 * (1000.0 / 24.0), 0.0, Mode::FrameBlending, true).is_none());
    }
}
