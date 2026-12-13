//! Vendored donor transition math - the shared helpers.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/mod.rs` (the helper
//! block, donor lines 195-300) and `vfx/mod.rs`.
//!
//! ADAPTATION
//! ----------
//! The donor works in LINEAR-LIGHT PREMULTIPLIED `f32` images. Octavius's
//! transition path is per-pixel over sRGB `u8` buffers, so this module works
//! in the donor's `[f32; 4]` linear-premultiplied space and the RENDERER owns
//! the colour bridge (decode sRGB -> linear -> premultiply on the way in,
//! unpremultiply -> encode sRGB on the way out). That is the same bridge the
//! other vendor modules use.
//!
//! The maths below is verbatim donor code.

use std::collections::HashMap;

pub mod cards;
pub mod dissolve;
pub mod frame;
pub mod grunge;
pub mod legacy;
pub mod lights;
pub mod motion;
pub mod special;
pub mod wipe;

pub use frame::{paint, Ctx, Frame, Image};

/// THE DONOR'S CONTRACT (donor `transitions/mod.rs:54-58`).
///
/// `p = 0` is EXACTLY the outgoing frame and `p = 1` is EXACTLY the
/// incoming frame. The donor short-circuits both ends before it dispatches
/// to a kernel, because a field sweep would otherwise land a pixel of the
/// wrong frame on the boundary.
///
/// Every ported module calls this first and returns `Some` when it applies,
/// so the contract holds for the module's own callers (and its own tests)
/// and not only for the renderer.
pub fn contract(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    if c.p <= 0.0 {
        return Some(c.a.to_linear());
    }
    if c.p >= 1.0 {
        return Some(c.b.to_linear());
    }
    let _ = id;
    None
}

/// Render a donor transition at the IMAGE level.
///
/// The donor's transitions paint whole frames and some of them resample A
/// and B away from the current pixel, so they cannot be expressed in a
/// per-pixel path. Each ported module exposes an `apply(id, ctx)` that
/// returns `None` for a kind it does not own; this is the donor's own
/// dispatch order (`transitions/mod.rs:65-71`).
///
/// The output is LINEAR-LIGHT PREMULTIPLIED `f32`, RGBA, 4 values per
/// pixel - the donor's `Image` layout. The renderer encodes it back to sRGB
/// `u8`.
pub fn apply_frame(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    // The two IMAGE-LEVEL dissolves (`blur_dissolve`, `mosaic_transition`).
    // The other four donor dissolves are PER-PIXEL kernels and stay on the
    // per-pixel path (`lib.rs`), so this module exposes them separately.
    dissolve::apply_frame(id, c)
        .or_else(|| wipe::apply(id, c))
        .or_else(|| motion::apply(id, c))
        .or_else(|| lights::apply(id, c))
        .or_else(|| grunge::apply(id, c))
        .or_else(|| special::apply(id, c))
        .or_else(|| legacy::apply(id, c))
        .or_else(|| cards::apply(id, c))
}

/// The DONOR transition id for an Octavius kind.
///
/// The Octavius kinds are kebab-case (`iris-box`) and the donor's are
/// snake_case (`iris_box`), so the default is a spelling change. Two kinds
/// do not correspond one-to-one and are named here:
///
///   - Octavius's `circle` IS the donor's `iris_round` (the donor has no
///     separate `circle` - its round iris is `iris_round`);
///   - Octavius's `clockWipe` IS the donor's `clock_wipe` (the camel-case
///     holdover from the original editor).
///
/// A kind with no donor counterpart (Octavius's own `star`, `push`,
/// `wipe`, ...) maps to an id no donor module owns, so the vendor dispatch
/// simply does not match and the host's own arm runs.
pub fn donor_id(kind: &str) -> String {
    match kind {
        "circle" => "iris_round".to_string(),
        "clockWipe" => "clock_wipe".to_string(),
        "wipe" => "wipe_host".to_string(),
        // FX-3: Octavius panel kinds dispatch to their donor kernels on
        // the CPU path. Generic rule below strips `fi-` / `-impact`;
        // irregular donor names are tabled here. `fi-blur-to-color` has
        // NO donor equivalent — it falls through to a donor id no module
        // owns, so the CPU path keeps its loud cross-dissolve degrade
        // (GPU bespoke shader covers it where a GPU exists). Keep in sync
        // with `ner_evaluation::types::fi_cpu_spelling`.
        "mosaic_impact" => "mosaic_transition".to_string(),
        "glitch_2" => "glitch".to_string(),
        "3d_roll" => "roll_3d".to_string(),
        "3d_spin" => "spin_3d".to_string(),
        "mirror_impact" => "mirror_transition".to_string(),
        other => {
            let mut base = other;
            for pfx in ["ocx-tr-", "ocx-", "fi-"] { if let Some(s) = base.strip_prefix(pfx) { base = s; break; } }
            let base = base.strip_suffix("-impact").or_else(|| base.strip_suffix("_impact")).unwrap_or(base);
            base.replace('-', "_")
        }
    }
}

/// `true` when the donor's id is owned by one of the ported modules.
///
/// The renderer asks this BEFORE it takes the per-pixel path: a ported
/// donor transition is IMAGE-LEVEL (it resamples A and B away from the
/// current pixel), so it cannot run in `apply_transition_pixel`.
pub fn is_frame_level_kind(kind: &str) -> bool {
    let id = donor_id(kind);
    let id = id.as_str();
    wipe::KINDS.contains(&id)
        || dissolve::FRAME_KINDS.contains(&id)
        || motion::KINDS.contains(&id)
        || lights::KINDS.contains(&id)
        || grunge::KINDS.contains(&id)
        || special::KINDS.contains(&id)
        || legacy::KINDS.contains(&id)
        || cards::KINDS.contains(&id)
}

/// FX-3 param bridge for Octavius (`fi-*`) panel kinds reaching donor
/// kernels on the CPU path. Snapshot params are keyed by TS control names;
/// donor kernels read donor names. Only ABSENT donor params are filled:
///   - `blockSize` → `block_size` (mosaic),
///   - `intensity` (0..100 %, TS default 50) → the donor's magnitude param
///     (`amount`/`shake`) scaled from its definition default, so the TS
///     default reproduces the donor default exactly and 100 % doubles it.
/// Everything else (e.g. `points`, which already matches the donor name)
/// passes through untouched, as do non-`fi-*` kinds.
pub fn bridge_fi_params(
    donor_kind: &str,
    params: &std::collections::HashMap<String, f64>,
) -> std::collections::HashMap<String, f64> {
    let mut out = params.clone();
    if let Some(v) = params.get("blockSize") {
        out.entry("block_size".to_string()).or_insert(*v);
    }
    if let Some(intensity) = params.get("intensity") {
        for name in ["amount", "shake"] {
            if !out.contains_key(name) {
                if let Some(Default::Num(default)) = donor_default(donor_kind, name) {
                    out.insert(name.to_string(), default * (intensity / 50.0));
                }
            }
        }
    }
    out
}

/// The donor's easing curves (`transitions/mod.rs:251-263`), verbatim.
#[inline]
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}
#[inline]
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
#[inline]
pub fn ease_in(t: f32) -> f32 {
    t.clamp(0.0, 1.0).powi(3)
}

/// Average of `n` samples of `img` along the segment centred on (x, y) with
/// half-extent (dx, dy) (donor `transitions/mod.rs:303-316`).
pub fn line_blur(img: &Image, x: f32, y: f32, dx: f32, dy: f32, n: usize) -> [f32; 4] {
    if n <= 1 || (dx.abs() + dy.abs()) < 0.5 {
        return img.sample_bilinear_clamped(x, y);
    }
    let mut acc = [0.0; 4];
    for i in 0..n {
        let t = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
        let s = img.sample_bilinear_clamped(x + dx * t, y + dy * t);
        for k in 0..4 {
            acc[k] += s[k];
        }
    }
    scale4(acc, 1.0 / n as f32)
}

/// Zoom (radial streak) blur towards (cx, cy) (donor
/// `transitions/mod.rs:319-322`).
pub fn zoom_blur(img: &Image, x: f32, y: f32, cx: f32, cy: f32, k: f32, n: usize) -> [f32; 4] {
    let (dx, dy) = ((x - cx) * k * 0.5, (y - cy) * k * 0.5);
    line_blur(img, x - dx, y - dy, dx, dy, n)
}

/// Spin blur about (cx, cy) over `ang` radians (donor
/// `transitions/mod.rs:324-339`).
pub fn spin_blur(img: &Image, x: f32, y: f32, cx: f32, cy: f32, ang: f32, n: usize) -> [f32; 4] {
    if n <= 1 || ang.abs() < 1e-4 {
        return img.sample_bilinear_clamped(x, y);
    }
    let (rx, ry) = (x - cx, y - cy);
    let mut acc = [0.0; 4];
    for i in 0..n {
        let a = (i as f32 / (n - 1) as f32 - 0.5) * ang;
        let (s, c) = a.sin_cos();
        let p = img.sample_bilinear_clamped(cx + rx * c - ry * s, cy + rx * s + ry * c);
        for k in 0..4 {
            acc[k] += p[k];
        }
    }
    scale4(acc, 1.0 / n as f32)
}

/// Disc (bokeh-like) blur of radius `r` with `n` golden-angle samples
/// (donor `transitions/mod.rs:341-355`).
pub fn disc_blur(img: &Image, x: f32, y: f32, r: f32, n: usize) -> [f32; 4] {
    if r < 0.5 || n <= 1 {
        return img.sample_bilinear_clamped(x, y);
    }
    let mut acc = [0.0; 4];
    for i in 0..n {
        let rr = r * ((i as f32 + 0.5) / n as f32).sqrt();
        let a = i as f32 * 2.399_963;
        let p = img.sample_bilinear_clamped(x + rr * a.cos(), y + rr * a.sin());
        for k in 0..4 {
            acc[k] += p[k];
        }
    }
    scale4(acc, 1.0 / n as f32)
}

/// Sample count for a blur of extent `len` pixels (donor
/// `transitions/mod.rs:358-359`).
#[inline]
pub fn taps(len: f32) -> usize {
    ((len.abs() * 0.5).ceil() as usize).clamp(1, 40)
}

/// Gaussian-blurred copy (sigma in pixels) (donor `transitions/mod.rs:362-368`).
///
/// The donor calls `crate::effects::gaussian`, which is the three-box-pass
/// Gaussian; Octavius's vendored `vendor::lights::gaussian_f32` is the same
/// algorithm on the same buffer layout.
pub fn blurred(img: &Image, sigma: f32) -> Image {
    let mut out = img.clone();
    if sigma > 0.3 {
        crate::vendor::lights::gaussian_f32(&mut out.px, out.w, out.h, sigma, sigma, true);
    }
    out
}

/// Horizontal-wrap bilinear sample (equirectangular frames) (donor
/// `transitions/mod.rs:370-389`).
pub fn sample_wrap(img: &Image, x: f32, y: f32) -> [f32; 4] {
    if img.w == 0 || img.h == 0 {
        return [0.0; 4];
    }
    let w = img.w as f32;
    let xw = (x - 0.5).rem_euclid(w);
    let x0 = xw.floor();
    let tx = xw - x0;
    let x0 = x0 as usize % img.w;
    let x1 = (x0 + 1) % img.w;
    let fy = (y - 0.5).clamp(0.0, img.h as f32 - 1.0);
    let y0 = fy.floor() as usize;
    let y1 = (y0 + 1).min(img.h - 1);
    let ty = fy - y0 as f32;
    let (a, b, c, d) = (
        img.get(x0, y0),
        img.get(x1, y0),
        img.get(x0, y1),
        img.get(x1, y1),
    );
    let mut o = [0.0; 4];
    for k in 0..4 {
        let top = a[k] + (b[k] - a[k]) * tx;
        let bot = c[k] + (d[k] - c[k]) * tx;
        o[k] = top + (bot - top) * ty;
    }
    o
}

/// Average a per-pixel scene over `n` time samples spread over `shutter` (in
/// progress units) around `p` (motion blur) (donor
/// `transitions/mod.rs:393-406`).
pub fn temporal(
    x: f32,
    y: f32,
    p: f32,
    shutter: f32,
    n: usize,
    f: &(impl Fn(f32, f32, f32) -> [f32; 4] + Sync),
) -> [f32; 4] {
    if n <= 1 || shutter <= 1e-5 {
        return f(x, y, p);
    }
    let mut acc = [0.0; 4];
    for i in 0..n {
        let q = (p + (i as f32 / (n - 1) as f32 - 0.5) * shutter).clamp(0.0, 1.0);
        let c = f(x, y, q);
        for k in 0..4 {
            acc[k] += c[k];
        }
    }
    scale4(acc, 1.0 / n as f32)
}

/// Motion-blur settings from the `motion_blur` param: (shutter in progress
/// units, samples) (donor `transitions/mod.rs:408-411`).
pub fn shutter(t: &Tx<'_>, max: f32) -> (f32, usize) {
    let mb = t.frac("motion_blur").clamp(0.0, 1.0);
    if mb <= 0.0 {
        (0.0, 1)
    } else {
        (max * mb, ((mb * 12.0).ceil() as usize).clamp(2, 12))
    }
}

/// The transition's parameters and progress, in the donor's accessor style.
///
/// The donor's `Tx` reads a typed `EffectInstance`; Octavius's transition
/// parameters are a flat `HashMap<String, f64>`, so the accessors are
/// re-expressed over it. The SEMANTICS are the donor's:
///
///   - `num`  - a raw float (0 when absent);
///   - `frac` - a PERCENTAGE as 0..1 (`num / 100`);
///   - `px`   - a pixel size in working pixels (`num.max(0) * scale`), and
///     Octavius's working scale is 1, so it is the raw value;
///   - `choice` - a choice parameter's INDEX;
///   - `flag` - a boolean parameter;
///   - `color` - an opaque linear-light RGBA.
pub struct Tx<'a> {
    /// The donor transition id (`burn_alpha`, `dip_to_color`, `luma_fade`).
    ///
    /// Needed because the donor's parameter accessors fall back to the
    /// DEFINITION default for the transition - and the definition is keyed by
    /// the transition id. See [`donor_default`].
    pub kind: &'a str,
    /// Progress through the transition, 0..1.
    pub p: f32,
    /// The transition's parameters.
    pub params: &'a HashMap<String, f64>,
    /// Working width in pixels.
    pub w: usize,
    /// Working height in pixels.
    pub h: usize,
    /// The working width as a float (the donor's `Tx::wf`).
    pub wf: f32,
    /// The working height as a float (the donor's `Tx::hf`).
    pub hf: f32,
    /// Working pixels per authored pixel (the donor's `Tx::scale`).
    ///
    /// Octavius's kernels run at the clip's own raster resolution, so the
    /// scale is 1 - the same value the donor uses for a native render.
    pub scale: f32,
}

impl<'a> Tx<'a> {
    /// Build a `Tx` for the per-pixel kernels (no frames attached).
    pub fn new(
        kind: &'a str,
        p: f32,
        params: &'a HashMap<String, f64>,
        w: usize,
        h: usize,
    ) -> Self {
        Self {
            kind,
            p,
            params,
            w,
            h,
            wf: w as f32,
            hf: h as f32,
            scale: 1.0,
        }
    }

    /// The `center` parameter in working pixels (the donor's `Tx::center`).
    ///
    /// The donor stores it as a Vec2 whose NaN components mean "the frame
    /// centre". Octavius's transition parameters are a flat `f64` map with
    /// no vector type, so the centre is always the frame centre - the
    /// donor's own default.
    pub fn center(&self) -> (f32, f32) {
        (self.wf / 2.0, self.hf / 2.0)
    }
}

/// A transition parameter's DONOR definition default.
///
/// The donor's `Tx::value` returns the instance value, and falls back to the
/// DEFINITION default when the instance lacks the param
/// (`e.param(id).or_else(def default)`). Our transition parameters are a flat
/// map that simply omits anything the panel did not send, so without this
/// table an absent param reads as 0 and the donor's default is LOST:
/// `burn_alpha` would burn with softness 0 (not 25 %), `luma_fade` with a
/// near-hard edge (not 20 %), and `dip_to_color` with a white dip (not the
/// donor's red).
///
/// Donor source: `filmcraft-main/crates/project/src/vtransition.rs` - the
/// `tr(...)` definitions for `burn_alpha` (colour `[1.0, 0.45, 0.1]`,
/// softness 25.0, seed 1.0), `dip_to_color` (colour `[0.85, 0.2, 0.2]`,
/// hold 0.0) and `luma_fade` (source 0, softness 20.0, invert false).
#[derive(Debug, Clone, Copy)]
pub enum Default {
    Num(f64),
    Choice(u32),
    Flag(bool),
    /// A colour in DISPLAY space, 0..1.
    Color([f64; 4]),
}

/// The donor's definition defaults for the parameters our ported transitions
/// read. Keyed by (donor transition id, parameter id).
///
/// The transition id is matched in EITHER spelling: the donor's snake_case
/// (`burn_alpha`) or Octavius's kebab-case kind (`burn-alpha`). The renderer
/// dispatches on the kebab-case kind, the donor's registry uses snake_case, and
/// the difference is pure spelling - normalising it here keeps one table.
pub fn donor_default(kind: &str, id: &str) -> Option<Default> {
    let kind = kind.replace('-', "_");
    Some(match (kind.as_str(), id) {
        // burn_alpha: colour("burn_color", ..., [1.0, 0.45, 0.1, 1.0]),
        //             num("softness", ..., 25.0, 100.0, "%"), seed() [1.0]
        ("burn_alpha", "burn_color") => Default::Color([1.0, 0.45, 0.1, 1.0]),
        ("burn_alpha", "softness") => Default::Num(25.0),
        ("burn_alpha", "seed") => Default::Num(1.0),
        // dip_to_color: colour("color", ..., [0.85, 0.2, 0.2, 1.0]),
        //               num("hold", ..., 0.0, 90.0, "%")
        ("dip_to_color", "color") => Default::Color([0.85, 0.2, 0.2, 1.0]),
        ("dip_to_color", "hold") => Default::Num(0.0),
        // luma_fade: ch("source", ..., ["Outgoing","Incoming"], 0),
        //            num("softness", ..., 20.0, 100.0, "%"), b("invert", ..., false)
        ("luma_fade", "source") => Default::Choice(0),
        ("luma_fade", "softness") => Default::Num(20.0),
        ("luma_fade", "invert") => Default::Flag(false),

        // ---- The WIPE family (donor `vtransition.rs`) ----
        //
        // Every wipe carries the shared border block
        // (`fn border()`): num("border_width", 0.0),
        // colour("border_color", [0,0,0,1]),
        // ch("antialias", AA_OPTS, 1).
        ("linear_wipe", "border_width") => Default::Num(0.0),
        ("linear_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("linear_wipe", "antialias") => Default::Choice(1),
        // angle("angle", "Wipe Angle", 90.0), feather(0.0)
        ("linear_wipe", "angle") => Default::Num(90.0),
        ("linear_wipe", "feather") => Default::Num(0.0),
        // angle("angle", 90.0), feather(300.0)
        ("soft_wipe", "border_width") => Default::Num(0.0),
        ("soft_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("soft_wipe", "antialias") => Default::Choice(1),
        ("soft_wipe", "angle") => Default::Num(90.0),
        ("soft_wipe", "feather") => Default::Num(300.0),
        // centre(), angle("start", "Start Angle", 0.0), feather(0.0)
        ("clock_wipe", "border_width") => Default::Num(0.0),
        ("clock_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("clock_wipe", "antialias") => Default::Choice(1),
        ("clock_wipe", "start") => Default::Num(0.0),
        ("clock_wipe", "feather") => Default::Num(0.0),
        // ch("corner", "Corner", CORNER_OPTS, 0), feather(0.0)
        ("radial_wipe", "border_width") => Default::Num(0.0),
        ("radial_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("radial_wipe", "antialias") => Default::Choice(1),
        ("radial_wipe", "corner") => Default::Choice(0),
        ("radial_wipe", "feather") => Default::Num(0.0),
        // centre(), range("points", 5.0), range("inner", 45.0, "%"),
        // angle("rotation", 0.0), feather(0.0)
        ("star_wipe", "border_width") => Default::Num(0.0),
        ("star_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("star_wipe", "antialias") => Default::Choice(1),
        ("star_wipe", "points") => Default::Num(5.0),
        ("star_wipe", "inner") => Default::Num(45.0),
        ("star_wipe", "rotation") => Default::Num(0.0),
        ("star_wipe", "feather") => Default::Num(0.0),
        // direction(), range("panels", 6.0), feather(0.0)
        ("panel_wipe", "border_width") => Default::Num(0.0),
        ("panel_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("panel_wipe", "antialias") => Default::Choice(1),
        ("panel_wipe", "direction") => Default::Choice(3),
        ("panel_wipe", "panels") => Default::Num(6.0),
        ("panel_wipe", "feather") => Default::Num(0.0),
        // angle("angle", 90.0), range("plateaus", 5.0), feather(4.0)
        ("plateau_wipe", "border_width") => Default::Num(0.0),
        ("plateau_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("plateau_wipe", "antialias") => Default::Choice(1),
        ("plateau_wipe", "angle") => Default::Num(90.0),
        ("plateau_wipe", "plateaus") => Default::Num(5.0),
        ("plateau_wipe", "feather") => Default::Num(4.0),
        // direction(), num("stretch", 200.0, "px")
        ("stretch_wipe", "direction") => Default::Choice(3),
        ("stretch_wipe", "stretch") => Default::Num(200.0),
        // angle("angle", 90.0), colour("color", [0.2,0.9,1.0]),
        // num("glow", 40.0, "px"), amount(100.0), feather(0.0)
        ("neon_wipe", "border_width") => Default::Num(0.0),
        ("neon_wipe", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("neon_wipe", "antialias") => Default::Choice(1),
        ("neon_wipe", "angle") => Default::Num(90.0),
        ("neon_wipe", "color") => Default::Color([0.2, 0.9, 1.0, 1.0]),
        ("neon_wipe", "glow") => Default::Num(40.0),
        ("neon_wipe", "amount") => Default::Num(100.0),
        ("neon_wipe", "feather") => Default::Num(0.0),
        // The legacy irises: centre() + border()
        ("iris_round", "border_width") => Default::Num(0.0),
        ("iris_round", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("iris_round", "antialias") => Default::Choice(1),
        ("iris_box", "border_width") => Default::Num(0.0),
        ("iris_box", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("iris_box", "antialias") => Default::Choice(1),
        ("iris_diamond", "border_width") => Default::Num(0.0),
        ("iris_diamond", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("iris_diamond", "antialias") => Default::Choice(1),
        ("iris_cross", "border_width") => Default::Num(0.0),
        ("iris_cross", "border_color") => Default::Color([0.0, 0.0, 0.0, 1.0]),
        ("iris_cross", "antialias") => Default::Choice(1),
        // ch("orientation", "Orientation", AXIS_OPTS, 1)
        ("barn_doors", "orientation") => Default::Choice(1),
        // ch("corner", "Corner", CORNER_OPTS, 0)
        ("inset", "corner") => Default::Choice(0),
        // num("softness", 20.0, "%"), b("invert", false)
        ("vr_iris_wipe", "softness") => Default::Num(20.0),
        ("vr_iris_wipe", "invert") => Default::Flag(false),

        // ---- The GRUNGE & DISTORT family (donor `vtransition.rs:166-192`) ----
        // chaos: amount(60.0), seed()
        ("chaos", "amount") => Default::Num(60.0),
        ("chaos", "seed") => Default::Num(1.0),
        // earthquake: num("shake", 40.0, "px"), seed(), motion_blur()
        ("earthquake", "shake") => Default::Num(40.0),
        ("earthquake", "seed") => Default::Num(1.0),
        ("earthquake", "motion_blur") => Default::Num(50.0),
        // flicker: range("flickers", 8.0), seed()
        ("flicker", "flickers") => Default::Num(8.0),
        ("flicker", "seed") => Default::Num(1.0),
        // glass: num("cell_size", 90.0, "px"), num("refraction", 40.0, "px"), seed()
        ("glass", "cell_size") => Default::Num(90.0),
        ("glass", "refraction") => Default::Num(40.0),
        ("glass", "seed") => Default::Num(1.0),
        // glitch: amount(60.0), seed()
        ("glitch", "amount") => Default::Num(60.0),
        ("glitch", "seed") => Default::Num(1.0),
        // grunge: num("scale", 120.0, "px"), colour("edge_color", [0.22,0.14,0.08,1.0]),
        //         num("edge_width", 12.0, "px"), seed()
        ("grunge", "scale") => Default::Num(120.0),
        ("grunge", "edge_color") => Default::Color([0.22, 0.14, 0.08, 1.0]),
        ("grunge", "edge_width") => Default::Num(12.0),
        ("grunge", "seed") => Default::Num(1.0),
        // kaleidoscope: range("segments", 6.0), num("zoom", 30.0, "%")
        ("kaleidoscope", "segments") => Default::Num(6.0),
        ("kaleidoscope", "zoom") => Default::Num(30.0),
        // liquid_distortion: num("amount", 60.0, "px"), num("scale", 200.0, "px"), seed()
        ("liquid_distortion", "amount") => Default::Num(60.0),
        ("liquid_distortion", "scale") => Default::Num(200.0),
        ("liquid_distortion", "seed") => Default::Num(1.0),
        // tv_power: colour("glow_color", [0.85,0.95,1.0,1.0]), num("line", 4.0, "px")
        ("tv_power", "glow_color") => Default::Color([0.85, 0.95, 1.0, 1.0]),
        ("tv_power", "line") => Default::Num(4.0),
        // vhs_damage: amount(60.0), seed()
        ("vhs_damage", "amount") => Default::Num(60.0),
        ("vhs_damage", "seed") => Default::Num(1.0),

        // ---- The IMMERSIVE VIDEO / SMART TOOLS / TEXT families ----
        // vr_chroma_leaks: amount(70.0), seed()
        ("vr_chroma_leaks", "amount") => Default::Num(70.0),
        ("vr_chroma_leaks", "seed") => Default::Num(1.0),
        // vr_light_leaks: amount(70.0), seed()
        ("vr_light_leaks", "amount") => Default::Num(70.0),
        ("vr_light_leaks", "seed") => Default::Num(1.0),
        // vr_gradient_wipe: num("softness", 20.0, "%"), b("invert", false)
        ("vr_gradient_wipe", "softness") => Default::Num(20.0),
        ("vr_gradient_wipe", "invert") => Default::Flag(false),
        // vr_light_rays: centre(), amount(70.0)
        ("vr_light_rays", "amount") => Default::Num(70.0),
        // vr_mobius_zoom: num("zoom", 60.0, "%"), angle("twist", 180.0)
        ("vr_mobius_zoom", "zoom") => Default::Num(60.0),
        ("vr_mobius_zoom", "twist") => Default::Num(180.0),
        // vr_random_blocks: num("block_size", 80.0, "px"), num("softness", 10.0, "%"), seed()
        ("vr_random_blocks", "block_size") => Default::Num(80.0),
        ("vr_random_blocks", "softness") => Default::Num(10.0),
        ("vr_random_blocks", "seed") => Default::Num(1.0),
        // vr_spherical_blur: num("blur", 60.0, "px")
        ("vr_spherical_blur", "blur") => Default::Num(60.0),
        // shape_dissolve: ch("shape", 0), num("size", 120.0, "px"), num("softness", 2.0, "px"),
        //                angle("rotation", 0.0), ch("order", 0), seed()
        ("shape_dissolve", "shape") => Default::Choice(0),
        ("shape_dissolve", "size") => Default::Num(120.0),
        ("shape_dissolve", "softness") => Default::Num(2.0),
        ("shape_dissolve", "rotation") => Default::Num(0.0),
        ("shape_dissolve", "order") => Default::Choice(0),
        ("shape_dissolve", "seed") => Default::Num(1.0),
        // shape_flow: ch("shape", 0), direction(), num("softness", 4.0, "px")
        ("shape_flow", "shape") => Default::Choice(0),
        ("shape_flow", "direction") => Default::Choice(3),
        ("shape_flow", "softness") => Default::Num(4.0),
        // text_animator: range("columns", 24.0), range("rows", 10.0)
        ("text_animator", "columns") => Default::Num(24.0),
        ("text_animator", "rows") => Default::Num(10.0),
        // typewriter: range("columns", 32.0), range("rows", 12.0), b("cursor", true)
        ("typewriter", "columns") => Default::Num(32.0),
        ("typewriter", "rows") => Default::Num(12.0),
        ("typewriter", "cursor") => Default::Flag(true),

        // ---- The LIGHTS & BLURS family (donor `vtransition.rs:209-236`) ----
        // burn_chroma: amount(80.0)
        ("burn_chroma", "amount") => Default::Num(80.0),
        // chroma_leak: amount(70.0), seed()
        ("chroma_leak", "amount") => Default::Num(70.0),
        ("chroma_leak", "seed") => Default::Num(1.0),
        // cross_zoom: centre(), num("strength", 60.0, "%")
        ("cross_zoom", "strength") => Default::Num(60.0),
        // directional_blur_transition: angle("angle", 90.0), num("blur", 160.0, "px")
        ("directional_blur_transition", "angle") => Default::Num(90.0),
        ("directional_blur_transition", "blur") => Default::Num(160.0),
        // flare: colour("color", [1.0,0.8,0.55,1.0]), amount(80.0), angle("angle", 20.0)
        ("flare", "color") => Default::Color([1.0, 0.8, 0.55, 1.0]),
        ("flare", "amount") => Default::Num(80.0),
        ("flare", "angle") => Default::Num(20.0),
        // flash: colour("color", [1,1,1,1]), num("intensity", 100.0, "%")
        ("flash", "color") => Default::Color([1.0, 1.0, 1.0, 1.0]),
        ("flash", "intensity") => Default::Num(100.0),
        // glow: num("radius", 40.0, "px"), num("intensity", 80.0, "%")
        ("glow", "radius") => Default::Num(40.0),
        ("glow", "intensity") => Default::Num(80.0),
        // lens_blur: num("radius", 30.0, "px")
        ("lens_blur", "radius") => Default::Num(30.0),
        // light_leak: colour("color", [1.0,0.55,0.2,1.0]), amount(80.0), seed()
        ("light_leak", "color") => Default::Color([1.0, 0.55, 0.2, 1.0]),
        ("light_leak", "amount") => Default::Num(80.0),
        ("light_leak", "seed") => Default::Num(1.0),
        // light_sweep: angle("angle", 70.0), num("width", 160.0, "px"),
        //              colour("color", [1.0,0.97,0.9,1.0]), amount(80.0)
        ("light_sweep", "angle") => Default::Num(70.0),
        ("light_sweep", "width") => Default::Num(160.0),
        ("light_sweep", "color") => Default::Color([1.0, 0.97, 0.9, 1.0]),
        ("light_sweep", "amount") => Default::Num(80.0),
        // phosphor: colour("color", [0.55,1.0,0.6,1.0]), num("decay", 50.0, "%")
        ("phosphor", "color") => Default::Color([0.55, 1.0, 0.6, 1.0]),
        ("phosphor", "decay") => Default::Num(50.0),
        // radial_blur: centre(), range("angle", 40.0, "deg")
        ("radial_blur", "angle") => Default::Num(40.0),
        // ray: centre(), amount(80.0), num("length", 50.0, "%")
        ("ray", "amount") => Default::Num(80.0),
        ("ray", "length") => Default::Num(50.0),
        // solarize: amount(100.0)
        ("solarize", "amount") => Default::Num(100.0),
        // stripe: range("stripes", 8.0), angle("angle", 30.0), colour("color", [1,1,1,1])
        ("stripe", "stripes") => Default::Num(8.0),
        ("stripe", "angle") => Default::Num(30.0),
        ("stripe", "color") => Default::Color([1.0, 1.0, 1.0, 1.0]),
        // zoom_blur: centre(), num("strength", 50.0, "%")
        ("zoom_blur", "strength") => Default::Num(50.0),

        // ---- The LEGACY compatibility family (donor `vtransition.rs`) ----
        // blur_dissolve: num("blur", "Blur", 40.0, 400.0, "px")
        ("blur_dissolve", "blur") => Default::Num(40.0),
        // mosaic_transition: num("block_size", "Maximum Block Size", 64.0, "px"),
        //                    b("dissolve", "Dissolve Blocks", true)
        ("mosaic_transition", "block_size") => Default::Num(64.0),
        ("mosaic_transition", "dissolve") => Default::Flag(true),
        // gradient_wipe: fixed(f("softness", "Softness", 10.0, "%"))
        ("gradient_wipe", "softness") => Default::Num(10.0),
        // direction() == ch("direction", "Direction", DIR_OPTS, 3) - the
        // donor's own `legacy::dir` hard-codes the same fallback.
        ("wipe", "direction") => Default::Choice(3),
        ("push_legacy", "direction") => Default::Choice(3),
        ("slide_legacy", "direction") => Default::Choice(3),
        // ---- The MOTION family (donor `vtransition.rs`) ----
        // The donor's shared helpers, repeated per kind because the table is
        // keyed by (kind, id):
        //   direction()  -> ch("direction", DIR_OPTS, 3)      (vtransition.rs:65)
        //   motion_blur()-> num("motion_blur", 50.0, 100.0, "%") (vtransition.rs:68)
        ("push", "direction") => Default::Choice(3),
        ("push", "motion_blur") => Default::Num(50.0),
        ("slide", "direction") => Default::Choice(3),
        ("slide", "motion_blur") => Default::Num(50.0),
        ("split", "orientation") => Default::Choice(0),
        ("split", "motion_blur") => Default::Num(50.0),
        ("whip", "direction") => Default::Choice(3),
        ("whip", "blur") => Default::Num(80.0),
        ("roll", "direction") => Default::Choice(3),
        ("roll", "motion_blur") => Default::Num(50.0),
        ("roll_3d", "direction") => Default::Choice(3),
        ("roll_3d", "perspective") => Default::Num(50.0),
        ("film_roll", "direction") => Default::Choice(3),
        ("film_roll", "gap") => Default::Num(40.0),
        ("film_roll", "gap_color") => Default::Color([0.03, 0.03, 0.03, 1.0]),
        ("film_roll", "motion_blur") => Default::Num(50.0),
        ("stretch", "direction") => Default::Choice(3),
        ("block_motion", "direction") => Default::Choice(3),
        ("block_motion", "blocks") => Default::Num(6.0),
        ("block_motion", "motion_blur") => Default::Num(50.0),
        ("flip_motion", "direction") => Default::Choice(3),
        ("flip_motion", "perspective") => Default::Num(50.0),
        ("flip_motion", "motion_blur") => Default::Num(50.0),
        ("spin_3d", "direction") => Default::Choice(3),
        ("spin_3d", "perspective") => Default::Num(50.0),
        ("spinback_3d", "direction") => Default::Choice(3),
        ("spinback_3d", "depth") => Default::Num(60.0),
        ("fold_motion", "direction") => Default::Choice(3),
        ("fold_motion", "perspective") => Default::Num(50.0),
        ("pop_motion", "overshoot") => Default::Num(20.0),
        ("pop_motion", "motion_blur") => Default::Num(50.0),
        ("pull_motion", "direction") => Default::Choice(3),
        ("pull_motion", "motion_blur") => Default::Num(50.0),
        ("spin_motion", "rotation") => Default::Num(360.0),
        ("spin_motion", "spin") => Default::Choice(0),
        ("spin_motion", "motion_blur") => Default::Num(50.0),
        ("spring_motion", "direction") => Default::Choice(3),
        ("spring_motion", "bounce") => Default::Num(40.0),
        ("spring_motion", "motion_blur") => Default::Num(50.0),
        ("travel_motion", "direction") => Default::Choice(3),
        ("travel_motion", "zoom") => Default::Num(40.0),
        ("travel_motion", "motion_blur") => Default::Num(50.0),
        ("frame", "frame_width") => Default::Num(24.0),
        ("frame", "frame_color") => Default::Color([1.0, 1.0, 1.0, 1.0]),
        ("frame", "scale") => Default::Num(60.0),
        ("louver", "slats") => Default::Num(8.0),
        ("louver", "orientation") => Default::Choice(0),
        ("mirror_transition", "direction") => Default::Choice(3),
        ("page_peel", "corner") => Default::Choice(2),
        ("page_peel", "radius") => Default::Num(60.0),
        ("page_peel", "shadow") => Default::Flag(true),
        ("slice", "slices") => Default::Num(8.0),
        ("slice", "angle") => Default::Num(20.0),
        ("slice", "motion_blur") => Default::Num(50.0),
        ("wave", "direction") => Default::Choice(3),
        ("wave", "amplitude") => Default::Num(60.0),
        ("wave", "wavelength") => Default::Num(300.0),
        ("motion_camera", "zoom") => Default::Num(40.0),
        ("motion_camera", "rotation") => Default::Num(8.0),
        ("motion_camera", "motion_blur") => Default::Num(50.0),
        ("motion_tween", "scale") => Default::Num(15.0),
        ("whip_legacy", "direction") => Default::Choice(3),
        _ => return None,
    })
}

impl Tx<'_> {
    /// A raw float parameter.
    ///
    /// The instance value wins; then the donor's DEFINITION default; then 0.
    pub fn num(&self, id: &str) -> f32 {
        if let Some(v) = self.params.get(id) {
            if v.is_finite() {
                return *v as f32;
            }
        }
        match donor_default(self.kind, id) {
            Some(Default::Num(v)) => v as f32,
            _ => 0.0,
        }
    }

    /// A percentage parameter as 0..1.
    pub fn frac(&self, id: &str) -> f32 {
        self.num(id) / 100.0
    }

    /// A pixel-size parameter in working pixels.
    pub fn px(&self, id: &str) -> f32 {
        self.num(id).max(0.0)
    }

    /// A choice parameter's index.
    pub fn choice(&self, id: &str) -> u32 {
        if let Some(v) = self.params.get(id) {
            if v.is_finite() && *v >= 0.0 {
                return *v as u32;
            }
        }
        match donor_default(self.kind, id) {
            Some(Default::Choice(v)) => v,
            _ => 0,
        }
    }

    /// A boolean parameter.
    pub fn flag(&self, id: &str) -> bool {
        if let Some(v) = self.params.get(id) {
            if v.is_finite() {
                return *v != 0.0;
            }
        }
        match donor_default(self.kind, id) {
            Some(Default::Flag(v)) => v,
            _ => false,
        }
    }

    /// A colour parameter as opaque linear-light RGBA.
    ///
    /// The canonical colour convention in Octavius is `{key}R` / `{key}G` /
    /// `{key}B` with 0..1 channels (`octavius-core/src/transitions.rs:264-282`,
    /// "matching the GLSL uniforms and the WGSL dip colour"). This reads THAT
    /// convention; the retired `{id}_r` spelling could never match the
    /// encoder, so every colour fell back to white.
    ///
    /// An absent colour falls back to the donor's DEFINITION colour, not
    /// white - the donor does the same (`e.param(id).or_else(def default)`).
    pub fn color(&self, id: &str) -> [f32; 4] {
        let (r, g, b) = (
            self.params.get(&format!("{id}R")).copied(),
            self.params.get(&format!("{id}G")).copied(),
            self.params.get(&format!("{id}B")).copied(),
        );
        let display = match (r, g, b) {
            (Some(r), Some(g), Some(b)) => [r, g, b, 1.0],
            _ => match donor_default(self.kind, id) {
                Some(Default::Color(c)) => c,
                _ => return [1.0; 4],
            },
        };
        let l = |v: f64| crate::srgb_to_linear(v.clamp(0.0, 1.0)) as f32;
        [l(display[0]), l(display[1]), l(display[2]), 1.0]
    }

    /// The inverse working scale.
    ///
    /// The donor's `Tx::unit()` is `hf / 1080` (donor `transitions/mod.rs`),
    /// where `hf` is the working height. Our kernels run at native raster
    /// resolution, so the frame height is the working height.
    pub fn unit(&self) -> f32 {
        self.h as f32 / 1080.0
    }

    /// The `seed` parameter.
    pub fn seed(&self) -> u32 {
        self.num("seed").max(0.0) as u32
    }

    /// Unit motion vector of the `direction` parameter: the incoming clip
    /// enters FROM that side, so "From West" moves left -> right (+x).
    pub fn dir(&self) -> (f32, f32) {
        match self.choice("direction") {
            0 => (0.0, 1.0),
            1 => (-1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (1.0, 0.0),
        }
    }

    /// Frame extent along the direction of travel.
    pub fn travel(&self) -> f32 {
        let (dx, dy) = self.dir();
        (dx.abs() * self.w as f32 + dy.abs() * self.h as f32).max(1.0)
    }
}

/// Decode an sRGB straight-alpha byte pixel into the donor's LINEAR-LIGHT
/// PREMULTIPLIED `[f32; 4]`.
///
/// The donor's transition maths assumes premultiplied linear light. The
/// renderer's transition path hands over sRGB bytes, so this is the bridge
/// the vendor modules document.
pub fn decode(r: u8, g: u8, b: u8, a: u8) -> [f32; 4] {
    let al = a as f32 / 255.0;
    let l = |v: u8| crate::srgb_to_linear(v as f64 / 255.0) as f32;
    [l(r) * al, l(g) * al, l(b) * al, al]
}

/// Encode a LINEAR-LIGHT PREMULTIPLIED `[f32; 4]` back to sRGB straight-alpha
/// bytes - the inverse of [`decode`].
pub fn encode(c: [f32; 4]) -> (u8, u8, u8, u8) {
    let al = c[3].clamp(0.0, 1.0);
    let unpre = |v: f32| {
        if al > 1e-6 {
            (v / al).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let s = |v: f32| (crate::linear_to_srgb(unpre(v) as f64) * 255.0 + 0.5) as u8;
    (
        s(c[0]),
        s(c[1]),
        s(c[2]),
        (al * 255.0 + 0.5).min(255.0) as u8,
    )
}

/// Linear mix, donor `transitions/mod.rs:210-212`.
#[inline]
pub fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
        a[3] + (b[3] - a[3]) * k,
    ]
}

/// Premultiplied `src` over `dst`, donor `transitions/mod.rs:215-218`.
#[inline]
pub fn over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let k = 1.0 - src[3];
    [
        src[0] + dst[0] * k,
        src[1] + dst[1] * k,
        src[2] + dst[2] * k,
        src[3] + dst[3] * k,
    ]
}

/// Scale all four channels, donor `transitions/mod.rs:220-223`.
#[inline]
pub fn scale4(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, c[3] * k]
}

/// Add light `rgb x k` (keeps alpha at least as opaque as the light),
/// donor `transitions/mod.rs:225-227`.
#[inline]
pub fn add_light(c: [f32; 4], rgb: [f32; 4], k: f32) -> [f32; 4] {
    [
        c[0] + rgb[0] * k,
        c[1] + rgb[1] * k,
        c[2] + rgb[2] * k,
        (c[3] + k.max(0.0)).min(1.0),
    ]
}

/// Rec.709 luma, donor `transitions/mod.rs:229-231`.
#[inline]
pub fn luma(c: [f32; 4]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Perceptual (about gamma 2.2) luma of a premultiplied linear pixel,
/// donor `transitions/dissolve.rs:8-10`.
#[inline]
pub fn perceptual_luma(c: [f32; 4]) -> f32 {
    luma(c).clamp(0.0, 1.0).powf(1.0 / 2.2)
}

/// Smoothstep, donor `transitions/mod.rs:233-240`.
#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    if e1 <= e0 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 at both ends, 1 at the midpoint, donor `transitions/mod.rs:242-246`.
#[inline]
pub fn bell(p: f32) -> f32 {
    let t = 4.0 * p * (1.0 - p);
    t * t * (3.0 - 2.0 * t)
}

/// The A->B mix weight for "distort out, distort in" transitions: switches
/// around the midpoint, donor `transitions/mod.rs:248-250`.
#[inline]
pub fn mid_mix(p: f32) -> f32 {
    smoothstep(0.3, 0.7, p)
}

/// Integer hash to [0, 1), donor `transitions/mod.rs:267-275`.
#[inline]
pub fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ s.wrapping_mul(0xCB1A_B31F)
        ^ 0x9E37_79B9;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise in [0, 1) with unit cell size, donor
/// `transitions/mod.rs:277-289`.
#[inline]
pub fn vnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (xi as i32, yi as i32);
    let a = hash(i, j, s);
    let b = hash(i + 1, j, s);
    let c = hash(i, j + 1, s);
    let d = hash(i + 1, j + 1, s);
    let top = a + (b - a) * ux;
    let bot = c + (d - c) * ux;
    top + (bot - top) * uy
}

/// Fractal (4-octave) value noise in about [0, 1), donor
/// `transitions/mod.rs:291-300`.
#[inline]
pub fn fbm(x: f32, y: f32, s: u32) -> f32 {
    let (mut v, mut amp, mut f, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..4 {
        v += vnoise(x * f, y * f, s.wrapping_add(o * 101)) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    v / norm
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn fx3_donor_id_resolves_fi_kinds_to_donor_kernels() {
        // Generic rule: strip fi- prefix and -impact suffix.
        assert_eq!(donor_id("chaos"), "chaos");
        assert_eq!(donor_id("earthquake"), "earthquake");
        assert_eq!(donor_id("block_motion"), "block_motion");
        assert_eq!(donor_id("star_wipe_impact"), "star_wipe");
        assert_eq!(donor_id("stretch_impact"), "stretch");
        assert_eq!(donor_id("page_peel_impact"), "page_peel");
        // Irregular names are tabled.
        assert_eq!(donor_id("mosaic_impact"), "mosaic_transition");
        assert_eq!(donor_id("glitch_2"), "glitch");
        assert_eq!(donor_id("3d_roll"), "roll_3d");
        assert_eq!(donor_id("3d_spin"), "spin_3d");
        assert_eq!(donor_id("mirror_impact"), "mirror_transition");
        // No donor equivalent: stays unowned (GPU bespoke only).
        assert_eq!(donor_id("blur_to_color"), "blur_to_color");
        // Pre-existing mappings unchanged.
        assert_eq!(donor_id("circle"), "iris_round");
        assert_eq!(donor_id("clockWipe"), "clock_wipe");
        assert_eq!(donor_id("wipe"), "wipe_host");
        assert_eq!(donor_id("chaos"), "chaos");
        assert_eq!(donor_id("block_motion"), "block_motion");
    }

    #[test]
    fn fx3_fi_kinds_route_to_frame_level_donor_kernels() {
        for kind in [
            "chaos",
            "earthquake",
            "mosaic_impact",
            "star_wipe_impact",
            "block_motion",
            "burn_chroma",
        ] {
            assert!(is_frame_level_kind(kind), "{kind} must be frame-level on CPU");
        }
        assert!(
            !is_frame_level_kind("blur_to_color"),
            "no donor equivalent: must NOT claim frame-level support"
        );
    }

    #[test]
    fn fx3_bridge_fills_donor_param_names_only_when_absent() {
        // blockSize (TS) -> block_size (donor), without overwriting.
        let mut params = HashMap::new();
        params.insert("blockSize".to_string(), 30.0);
        let bridged = bridge_fi_params("mosaic_transition", &params);
        assert_eq!(bridged.get("block_size"), Some(&30.0));

        let mut params = HashMap::new();
        params.insert("blockSize".to_string(), 30.0);
        params.insert("block_size".to_string(), 12.0);
        let bridged = bridge_fi_params("mosaic_transition", &params);
        assert_eq!(bridged.get("block_size"), Some(&12.0), "explicit donor value wins");

        // intensity scales the donor default: 50% = default, 100% = 2x.
        let mut params = HashMap::new();
        params.insert("intensity".to_string(), 100.0);
        let bridged = bridge_fi_params("chaos", &params);
        assert_eq!(bridged.get("amount"), Some(&120.0), "chaos default 60 x2");

        let mut params = HashMap::new();
        params.insert("intensity".to_string(), 50.0);
        let bridged = bridge_fi_params("earthquake", &params);
        assert_eq!(bridged.get("shake"), Some(&40.0), "earthquake default 40 x1");
    }

    #[test]
    fn fx3_fi_chaos_renders_donor_scatter_not_cross_dissolve() {
        // End-to-end on the CPU frame path pieces: donor resolution +
        // Tx defaults must produce chaotic scatter at p=0.5, visibly
        // different from a uniform cross-dissolve mid-gray.
        let (w, h) = (16usize, 16usize);
        let a: Vec<u8> = vec![0; w * h * 4];
        let mut b: Vec<u8> = vec![0; w * h * 4];
        for i in (0..b.len()).step_by(4) {
            b[i] = 255;
            b[i + 1] = 255;
            b[i + 2] = 255;
            b[i + 3] = 255;
        }
        let donor = donor_id("chaos");
        let params: HashMap<String, f64> = HashMap::new();
        let bridged = bridge_fi_params(&donor, &params);
        let tx = Tx::new(&donor, 0.5, &bridged, w, h);
        let ctx = Ctx {
            tx,
            a: Frame::new(w, h, &a),
            b: Frame::new(w, h, &b),
        };
        let out = apply_frame(&donor, &ctx).expect("fi-chaos must reach the chaos kernel");
        let mut min = f32::MAX;
        let mut max = f32::MIN;
        for v in out.iter().step_by(4) {
            min = min.min(*v);
            max = max.max(*v);
        }
        assert!(
            max - min > 0.05,
            "chaos scatter must not be a uniform dissolve (range {})",
            max - min
        );
    }
}
