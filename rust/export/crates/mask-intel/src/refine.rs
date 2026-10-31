//! Raster refinement for matte-backed masks.
//!
//! A geometry mask feathers analytically (an erf ramp on its SDF) and expands
//! by shifting that SDF. A matte is already a raster, so the same authored
//! controls have to be applied to the frame pixels instead. This is the ONLY
//! place that happens: the CPU evaluator and the GPU executor both refine
//! through `MatteInput::resolve`, so they sample and upload the same
//! bytes and a soft edge cannot disagree between preview and export.
//!
//! Units match the geometry masks: both controls are fractions of the element
//! width, and a matte covers its element, so `norm * frame.width` is the value
//! in matte pixels.

use std::sync::Arc;

use crate::matte::{f32_to_f16, MatteFormat, MatteFrame};
use crate::matte_input::MatteAlpha;

/// Feather distance (visible transition width, so σ = ½·feather) and expansion
/// (positive dilates, negative erodes) for one matte entry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MatteRefine {
    pub feather_norm: f64,
    pub expansion_norm: f64,
}

impl MatteRefine {
    /// Non-finite and negative feather, and non-finite expansion, are the
    /// absence of a control rather than a value, so they read as identity.
    pub fn from_norms(feather_norm: f64, expansion_norm: f64) -> Self {
        Self {
            feather_norm: if feather_norm.is_finite() && feather_norm > 0.0 {
                feather_norm
            } else {
                0.0
            },
            expansion_norm: if expansion_norm.is_finite() {
                expansion_norm
            } else {
                0.0
            },
        }
    }

    pub fn is_identity(&self) -> bool {
        self.feather_norm == 0.0 && self.expansion_norm == 0.0
    }

    /// Expansion is authored against the VISIBLE region. An inverted matte
    /// stores that region's complement, so growing stored coverage would shrink
    /// what the user sees — the direction flips before any pixel work. Feather
    /// is a linear blur, so it needs no such adjustment.
    pub fn for_alpha(self, alpha: MatteAlpha) -> Self {
        match alpha {
            MatteAlpha::Coverage => self,
            MatteAlpha::Inverted => Self {
                feather_norm: self.feather_norm,
                expansion_norm: -self.expansion_norm,
            },
        }
    }

    /// Fixed-point identity for the GPU texture cache: two entries may sample
    /// the same set/timestamp with different refinement.
    pub fn cache_key(&self) -> (i64, i64) {
        (quantize(self.feather_norm), quantize(self.expansion_norm))
    }
}

fn quantize(value: f64) -> i64 {
    (value * 4096.0).round() as i64
}

/// A feather narrower than a quarter of a matte texel has nothing to smear.
const MIN_SIGMA_PX: f64 = 0.25;

/// Refine a frame. `None` means "the authored controls ask for nothing" and the
/// caller keeps sharing the provider's `Arc` — the untouched fast path.
pub fn refine_frame(frame: &Arc<MatteFrame>, refine: MatteRefine) -> Option<Arc<MatteFrame>> {
    if refine.is_identity() {
        return None;
    }
    let width = frame.width as usize;
    let height = frame.height as usize;
    let matte_w = f64::from(frame.width);
    let radius = (refine.expansion_norm.abs() * matte_w).round() as usize;
    let sigma = refine.feather_norm * matte_w * 0.5;
    let blur_radius = if sigma >= MIN_SIGMA_PX {
        box_radius(sigma)
    } else {
        0
    };
    if radius == 0 && blur_radius == 0 {
        return None;
    }

    let mut plane = read_plane(frame);
    let mut next = vec![0f32; plane.len()];
    let mut column = ColumnScratch::new(width.max(height));
    if radius > 0 {
        let dilate = refine.expansion_norm > 0.0;
        let mut work = ExtremumWork::new(width.max(height));
        // Separable pair of 1-D extrema = a square structuring element: an
        // honest approximation of a disk at matte scale, and O(pixels) at that.
        extremize(&mut plane, &mut next, width, height, radius, dilate, &mut work, &mut column);
    }
    if blur_radius > 0 {
        let mut work = BoxWork::new(width.max(height));
        // Three box passes per axis approximate a Gaussian with the target σ.
        for _ in 0..3 {
            blur_passes(&mut plane, &mut next, width, height, blur_radius, &mut work, &mut column);
        }
    }
    Some(Arc::new(encode_frame(frame, &plane)))
}

/// One separable extremum pass: rows, then columns. Double-buffered, because a
/// sliding window must never read the line it is writing.
fn extremize(
    plane: &mut Vec<f32>,
    next: &mut Vec<f32>,
    width: usize,
    height: usize,
    radius: usize,
    larger: bool,
    work: &mut ExtremumWork,
    column: &mut ColumnScratch,
) {
    for line in 0..height {
        let at = line * width;
        extremum_line(&plane[at..at + width], &mut next[at..at + width], radius, larger, work);
    }
    std::mem::swap(plane, next);
    for line in 0..width {
        column.gather(plane, line, height, width);
        extremum_line(
            &column.input[..height],
            &mut column.output[..height],
            radius,
            larger,
            work,
        );
        column.scatter(next, line, height, width);
    }
    std::mem::swap(plane, next);
}

/// One box pass: rows, then columns. Three of these approximate a Gaussian.
fn blur_passes(
    plane: &mut Vec<f32>,
    next: &mut Vec<f32>,
    width: usize,
    height: usize,
    radius: usize,
    work: &mut BoxWork,
    column: &mut ColumnScratch,
) {
    for line in 0..height {
        let at = line * width;
        box_line(&plane[at..at + width], &mut next[at..at + width], radius, work);
    }
    std::mem::swap(plane, next);
    for line in 0..width {
        column.gather(plane, line, height, width);
        box_line(
            &column.input[..height],
            &mut column.output[..height],
            radius,
            work,
        );
        column.scatter(next, line, height, width);
    }
    std::mem::swap(plane, next);
}

/// Per-line buffers so a column pass never aliases the filter's own scratch.
struct ColumnScratch {
    input: Vec<f32>,
    output: Vec<f32>,
}

impl ColumnScratch {
    fn new(len: usize) -> Self {
        Self {
            input: vec![0.0; len],
            output: vec![0.0; len],
        }
    }

    fn gather(&mut self, plane: &[f32], column: usize, height: usize, width: usize) {
        for (row, value) in self.input.iter_mut().enumerate().take(height) {
            *value = plane[row * width + column];
        }
    }

    fn scatter(&self, plane: &mut [f32], column: usize, height: usize, width: usize) {
        for (row, value) in self.output.iter().enumerate().take(height) {
            plane[row * width + column] = *value;
        }
    }
}

/// Window radius for a three-box Gaussian approximation with the target σ.
/// Three equal boxes of width `w` have σ² = (w² − 1) / 4, so w = √(4σ² + 1).
fn box_radius(sigma: f64) -> usize {
    let ideal = (4.0 * sigma * sigma + 1.0).sqrt().round().max(1.0) as usize;
    let odd = if ideal % 2 == 0 { ideal + 1 } else { ideal };
    odd / 2
}

/// One set of scratch buffers per filtered line, sized to the longest line, so
/// a `&mut work` parameter always refers to the line being filtered.
struct BoxWork {
    prefix: Vec<f64>,
}

impl BoxWork {
    fn new(len: usize) -> Self {
        Self {
            prefix: Vec::with_capacity(len + len / 2 + 2),
        }
    }
}

/// Mean over a window of `2·radius + 1` samples, edges replicated. Prefix sums
/// keep this O(n) regardless of radius.
fn box_line(input: &[f32], output: &mut [f32], radius: usize, work: &mut BoxWork) {
    let n = input.len();
    if n == 0 {
        return;
    }
    if radius == 0 {
        output.copy_from_slice(input);
        return;
    }
    let window = 2 * radius + 1;
    let extended = n + 2 * radius;
    work.prefix.clear();
    work.prefix.reserve(extended + 1);
    work.prefix.push(0.0);
    let mut acc = 0.0f64;
    for e in 0..extended {
        let src = (e as isize - radius as isize).clamp(0, n as isize - 1) as usize;
        acc += f64::from(input[src]);
        work.prefix.push(acc);
    }
    for i in 0..n {
        output[i] = ((work.prefix[i + window] - work.prefix[i]) / window as f64) as f32;
    }
}

struct ExtremumWork {
    padded: Vec<f32>,
    /// Running extremum from each block's start toward its end.
    forward: Vec<f32>,
    /// Running extremum from each block's end toward its start.
    backward: Vec<f32>,
}

impl ExtremumWork {
    fn new(len: usize) -> Self {
        Self {
            padded: vec![0.0; len],
            forward: vec![0.0; len],
            backward: vec![0.0; len],
        }
    }
}

/// van Herk–Gil–Werman sliding extremum: per block, a forward running
/// extremum and a backward running extremum, then window max =
/// max(backward[start], forward[start + length - 1]). O(n) for any radius.
fn extremum_line(
    input: &[f32],
    output: &mut [f32],
    radius: usize,
    larger: bool,
    work: &mut ExtremumWork,
) {
    let n = input.len();
    if n == 0 {
        return;
    }
    if radius == 0 {
        output.copy_from_slice(input);
        return;
    }
    let window = 2 * radius + 1;
    let extended = n + 2 * radius;
    work.padded.resize(extended, 0.0);
    work.forward.resize(extended, 0.0);
    work.backward.resize(extended, 0.0);
    for (e, value) in work.padded.iter_mut().enumerate().take(extended) {
        let src = (e as isize - radius as isize).clamp(0, n as isize - 1) as usize;
        *value = input[src];
    }
    let pick = |a: f32, b: f32| if larger { a.max(b) } else { a.min(b) };
    let mut start = 0usize;
    while start < extended {
        let end = (start + window).min(extended);
        work.forward[start] = work.padded[start];
        for i in start + 1..end {
            work.forward[i] = pick(work.forward[i - 1], work.padded[i]);
        }
        work.backward[end - 1] = work.padded[end - 1];
        for i in (start..end - 1).rev() {
            work.backward[i] = pick(work.backward[i + 1], work.padded[i]);
        }
        start = end;
    }
    for i in 0..n {
        output[i] = pick(work.backward[i], work.forward[i + window - 1]);
    }
}

fn read_plane(frame: &MatteFrame) -> Vec<f32> {
    let mut plane = Vec::with_capacity((frame.width * frame.height) as usize);
    for y in 0..frame.height {
        for x in 0..frame.width {
            plane.push(frame.texel(x, y));
        }
    }
    plane
}

/// Re-encode into the frame's own storage. Rounding at 8 bits is exact
/// (`v * 255 + 0.5`); 16-bit float keeps the blurred ramp monotone.
fn encode_frame(frame: &MatteFrame, plane: &[f32]) -> MatteFrame {
    let mut data = vec![0u8; plane.len() * frame.format.bytes_per_px()];
    for (i, value) in plane.iter().enumerate() {
        let value = value.clamp(0.0, 1.0);
        let at = i * frame.format.bytes_per_px();
        match frame.format {
            MatteFormat::R8Unorm => data[at] = (value * 255.0 + 0.5) as u8,
            MatteFormat::R16Float => {
                let bits = f32_to_f16(value);
                data[at] = (bits & 0xff) as u8;
                data[at + 1] = (bits >> 8) as u8;
            }
        }
    }
    MatteFrame::new(
        frame.width,
        frame.height,
        frame.pts,
        frame.format,
        data,
        frame.confidence,
    )
    .expect("refined plane keeps the frame's dimensions")
}
