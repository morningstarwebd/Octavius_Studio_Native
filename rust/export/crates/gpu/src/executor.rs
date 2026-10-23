use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use wgpu::{self, BufferUsages, CommandEncoderDescriptor, TextureFormat, TextureUsages};

use ner_decoder::FrameProvider;
use ner_render_graph::types::*;
use ner_render_graph::validate;

/// Scale a `WordBox`'s geometry by the SSAA factor so the red box hugs the text
/// identically after the raster is downsampled. Without this the box padding /
/// border / radius / shadow came out `rsÃ—` too tight relative to Preview.
fn scale_box_geometry(b: &mut ner_evaluation::types::WordBox, rs: f64) {
    b.padding_x *= rs;
    b.padding_y *= rs;
    b.radius_tl *= rs;
    b.radius_tr *= rs;
    b.radius_bl *= rs;
    b.radius_br *= rs;
    b.blur *= rs;
    if let Some(bd) = b.border.as_mut() {
        bd.width *= rs;
    }
    if let Some(sh) = b.shadow.as_mut() {
        sh.x *= rs;
        sh.y *= rs;
        sh.blur *= rs;
    }
}

use crate::device::GpuDevice;
use crate::readback_ring::ReadbackRing;
use crate::resource_budget::{GPU_LAST_GOOD_MEDIA_MAX_ENTRIES, GPU_MEDIA_TEXTURE_BUDGET_BYTES};
use crate::shader_cache::ShaderCache;
use crate::shaders;

fn diag_enabled() -> bool {
    std::env::var("EXPORT_DIAG")
        .map(|v| v == "1")
        .unwrap_or(false)
}

/// Rounded-rect containment test in pixel coordinates. `radius_px` is the
/// corner radius; matches the CPU renderer's shape geometry (radius is a
/// fraction of half the smaller rect dimension).
fn rounded_rect_hit(px: f64, py: f64, w: f64, h: f64, radius_px: f64) -> bool {
    let hw = w / 2.0;
    let hh = h / 2.0;
    let r = (radius_px / hw.min(hh)).clamp(0.0, 1.0);
    if r <= 0.0 {
        return px >= 0.0 && px <= w && py >= 0.0 && py <= h;
    }
    let ax = ((px - hw) / hw).abs();
    let ay = ((py - hh) / hh).abs();
    if ax <= 1.0 - r && ay <= 1.0 - r {
        return true;
    }
    if ax > 1.0 || ay > 1.0 {
        return false;
    }
    let dx = ax - (1.0 - r);
    let dy = ay - (1.0 - r);
    dx * dx + dy * dy <= r * r
}

fn should_log_frame(frame_idx: u64) -> bool {
    frame_idx == 0 || frame_idx % 15 == 0
}

/// Stable identity of a media node's held (last-good) frame.
///
/// The graph's node ids are POSITIONAL: `render-graph`'s builder numbers the
/// visible clips of THIS frame (`__node_7` = "the 7th visible clip"), so the
/// same id denotes a different clip the moment the visible-clip set changes.
/// Keying the held frame by node id would therefore let one clip replay
/// another clip's pixels.
///
/// The provider key IS the clip's identity (`{src}\u{1}{clip_id}`, built by
/// `ner_evaluation::types::provider_key_for`) and is stable across frames, so
/// it is the correct hold key. The node id remains the fallback for graphs
/// that carry no provider key (legacy snapshots and unit-test graphs).
fn media_hold_key(provider_key: &str, node_id: &str) -> String {
    if provider_key.is_empty() {
        node_id.to_string()
    } else {
        provider_key.to_string()
    }
}

fn full_checksum(data: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for &byte in data.iter() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

fn average_rgba(data: &[u8]) -> (u8, u8, u8, u8) {
    if data.is_empty() {
        return (0, 0, 0, 0);
    }
    let mut r: u64 = 0;
    let mut g: u64 = 0;
    let mut b: u64 = 0;
    let mut a: u64 = 0;
    let pixels = data.len() / 4;
    for chunk in data.chunks_exact(4) {
        r += chunk[0] as u64;
        g += chunk[1] as u64;
        b += chunk[2] as u64;
        a += chunk[3] as u64;
    }
    (
        (r / pixels as u64) as u8,
        (g / pixels as u64) as u8,
        (b / pixels as u64) as u8,
        (a / pixels as u64) as u8,
    )
}

fn log_texture_diag(
    frame_idx: u64,
    label: &str,
    node_id: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
) {
    if !diag_enabled() || !should_log_frame(frame_idx) {
        return;
    }
    let checksum = full_checksum(rgba);
    let (ar, ag, ab, aa) = average_rgba(rgba);
    tracing::info!(
        "[GPU] Texture: frame={} node={}\n  Checkpoint: {}\n  Resolution: {}x{}\n  Checksum: 0x{:06X}\n  Average RGB: ({}, {}, {})\n  Average Alpha: {}\n  Total Bytes: {}",
        frame_idx, node_id, label, width, height, checksum, ar, ag, ab, aa, rgba.len(),
    );
}

type PipelinePair = (wgpu::RenderPipeline, wgpu::BindGroupLayout);

/// Helper: compute min/max RGBA from a pixel buffer.
fn min_max_rgba(pixels: &[u8]) -> (u8, u8, u8, u8, u8, u8, u8, u8) {
    let (mut r_min, mut r_max) = (255u8, 0u8);
    let (mut g_min, mut g_max) = (255u8, 0u8);
    let (mut b_min, mut b_max) = (255u8, 0u8);
    let (mut a_min, mut a_max) = (255u8, 0u8);
    for chunk in pixels.chunks(4) {
        r_min = r_min.min(chunk[0]);
        r_max = r_max.max(chunk[0]);
        g_min = g_min.min(chunk[1]);
        g_max = g_max.max(chunk[1]);
        b_min = b_min.min(chunk[2]);
        b_max = b_max.max(chunk[2]);
        a_min = a_min.min(chunk[3]);
        a_max = a_max.max(chunk[3]);
    }
    (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max)
}

/// Executes a RenderGraph on the GPU using real wgpu render pipelines.
///
/// Each node type produces a GPU texture. Intermediate render targets are
/// created on demand. All shaders are compiled once and cached. Uniform
/// buffers are written per-frame via Queue write_buffer.
/// One primary-frame media fetch that failed while executing a graph.
///
/// Recorded, never thrown: the CALLER chooses the policy (the playing worker
/// holds its last frame, one-shot stills fail loudly). Without this record a
/// held-last-good texture or a blank fallback degrades to `Ok` pixels and no
/// caller can tell "valid frame" from "media missing". This is the GPU
/// equivalent of the CPU renderer's `FrameFetchFailure`.
#[derive(Debug, Clone)]
pub struct GpuFetchFailure {
    /// Graph node that owns the failed fetch (`RenderNode::Media::node_id`).
    ///
    /// This is the DECISIVE identity when two clips share one `src`: the
    /// provider key is the `src`, so `src` alone cannot say which of two
    /// concurrent Media nodes missed. The node id is unique per Media node and
    /// survives into the failure record, so attribution is never ambiguous.
    pub node_id: String,
    /// Source identifier matching the FrameProvider map key.
    pub src: String,
    /// Media-local time in ms requested from the provider.
    pub local_time_ms: f64,
    pub reason: GpuFetchFailureReason,
}

/// Why a GPU media fetch failed. Mirrors the CPU renderer's
/// `FrameFetchFailureReason` so the pipeline can convert losslessly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuFetchFailureReason {
    /// No provider for the source (missing/offline media).
    ProviderNotFound,
    /// A provider exists but `get_frame` failed, or it returned the
    /// decoder's gray-16 fallback pixels (the outgoing-tail dead zone).
    DecodeFailed,
    /// A preview request was cancelled because a newer generation replaced it.
    /// This is control flow, not media corruption, and must never be surfaced
    /// to the editor as a decoder failure.
    Cancelled,
    /// The provider returned a frame whose PAYLOAD is unusable: a zero
    /// dimension, a byte count that does not match `width * height * 4`, or an
    /// explicitly synthetic placeholder.
    ///
    /// This is a genuine provider fault, unlike a live miss: a frame that is
    /// "not ready yet" is a timing outcome, while a frame that arrives with
    /// the wrong shape is broken data and must be reported as such.
    InvalidFrame,
}

/// Per-kind wall times (microseconds) accumulated over one [`RenderGraphExecutor::execute`] call.
///
/// Diagnostic only: this is what lets a frame summary report a nonzero
/// `decode=` on the GPU path. Before it existed the pipeline filled GPU
/// frames with a zeroed stage struct, so a summary could show `decode=0.0`
/// while the Media node had waited hundreds of milliseconds on the provider
/// — the single most misleading number in the playback logs.
///
/// Attribution is per graph NODE, not per subsystem: a Transition node that
/// internally waits on a provider attributes that wait to `transition_us`,
/// not `media_us`. Node-level honesty first; the split inside a node comes
/// later if transition frames dominate the misses.
#[derive(Debug, Clone, Copy, Default)]
pub struct GpuNodeTimings {
    /// `Media` nodes: provider `get_frame` + decode + texture upload.
    pub media_us: u64,
    /// `EffectStack` / `Adjustment` / `MaskNode` nodes.
    pub effect_us: u64,
    /// `Transition` nodes (both media legs + blend).
    pub transition_us: u64,
    /// `Composite` nodes.
    pub composite_us: u64,
    /// `GlobalGrading` nodes.
    pub grading_us: u64,
    /// Final `readback_texture` of the output texture (presentation span).
    pub readback_us: u64,
    /// Every other node kind (Copy/SolidColor/Shape/Transform/Crop/Text/Output).
    pub other_us: u64,
    /// GPU pipelines (and therefore shader variants) compiled during THIS
    /// execute call. wgpu compiles a pipeline on first use, so a non-zero
    /// value is the first-frame-for-this-variant signature — the honest
    /// explanation for a hundreds-of-milliseconds GPU outlier that is NOT
    /// "the GPU is slow". Steady-state frames report 0.
    pub pipeline_builds: usize,
}

pub struct RenderGraphExecutor {
    pub device: GpuDevice,
    pub shaders: ShaderCache,
    /// The bounded pool of GPU-mappable readback buffers.
    ///
    /// The retired path allocated a fresh buffer for every readback and
    /// dropped it right after unmapping. The ring keeps a small, bounded set
    /// alive and reuses them, so the steady state allocates nothing and the
    /// GPU memory footprint does not grow with the frame rate.
    readback_ring: ReadbackRing,
    sampler: wgpu::Sampler,
    /// Font store for CPU text rasterization. Text nodes are rasterized on
    /// CPU (ab_glyph) and uploaded as GPU textures â€” the executor composites
    /// them like any other node. The render graph is identical; only the
    /// texture source differs.
    font_store: std::sync::Arc<ner_evaluation::text_renderer::FontStore>,
    // Cached pipelines (created on first use, wrapped in Arc since Clone is not
    // available on wgpu 0.19's RenderPipeline / BindGroupLayout)
    copy_pipeline: Option<Arc<PipelinePair>>,
    transform_pipeline: Option<Arc<PipelinePair>>,
    crop_pipeline: Option<Arc<PipelinePair>>,
    dissolve_pipeline: Option<Arc<PipelinePair>>,
    additive_dissolve_pipeline: Option<Arc<PipelinePair>>,
    push_pipeline: Option<Arc<PipelinePair>>,
    slide_pipeline: Option<Arc<PipelinePair>>,
    wipe_pipeline: Option<Arc<PipelinePair>>,
    iris_circle_pipeline: Option<Arc<PipelinePair>>,
    iris_box_pipeline: Option<Arc<PipelinePair>>,
    clock_wipe_pipeline: Option<Arc<PipelinePair>>,
    dip_to_black_pipeline: Option<Arc<PipelinePair>>,
    dip_to_white_pipeline: Option<Arc<PipelinePair>>,
    star_pipeline: Option<Arc<PipelinePair>>,
    page_peel_pipeline: Option<Arc<PipelinePair>>,
    page_turn_pipeline: Option<Arc<PipelinePair>>,
    iris_diamond_pipeline: Option<Arc<PipelinePair>>,
    iris_cross_pipeline: Option<Arc<PipelinePair>>,
    // â”€â”€ Blend family (Phase 5B port) â”€â”€
    non_additive_dissolve_pipeline: Option<Arc<PipelinePair>>,
    film_dissolve_pipeline: Option<Arc<PipelinePair>>,
    fi_mosaic_impact_pipeline: Option<Arc<PipelinePair>>,
    // â”€â”€ Wipe family (Mask-Wipe Core) â”€â”€
    mask_wipe_pipeline: Option<Arc<PipelinePair>>,
    // â”€â”€ Transform family (Transform Core) â”€â”€
    transform_core_pipeline: Option<Arc<PipelinePair>>,
    mask_pipeline: Option<Arc<PipelinePair>>,
    mask_zero: Option<Arc<wgpu::Texture>>,
    over_blend_pipeline: Option<Arc<PipelinePair>>,
    composite_pipeline: Option<Arc<PipelinePair>>,
    grading_pipeline: Option<Arc<PipelinePair>>,
    effect_pipelines: HashMap<String, Arc<PipelinePair>>,
    perspective_pipelines: HashMap<String, Arc<PipelinePair>>,
    distortion_pipelines: HashMap<String, Arc<PipelinePair>>,
    overlay_pipelines: HashMap<String, Arc<PipelinePair>>,
    wipe_pipelines: HashMap<String, Arc<PipelinePair>>,
    transform_pipelines: HashMap<String, Arc<PipelinePair>>,
    cancellation: Option<tokio_util::sync::CancellationToken>,
    debug_first_frame: bool,
    /// Last successfully decoded media texture keyed by the media node's
    /// STABLE identity — the provider key (`{src}\u{1}{clip_id}`), i.e. the
    /// clip's own cursor identity.
    ///
    /// Keyed by clip, NOT src: two clips that reference the same source share
    /// one decoder, so a src key would let the outgoing clip's held frame
    /// silently become the incoming clip's frame during an additive-dissolve.
    /// Per-clip isolation guarantees a miss on one side can only ever replay
    /// that side's own previous frame.
    ///
    /// NOT keyed by the graph's node id: those are POSITIONAL (`__node_7` is
    /// "the 7th visible clip in THIS frame"), so a node key lets whichever
    /// clip happens to land on that index inherit a different clip's pixels
    /// the moment the visible-clip set changes.
    last_good_media: HashMap<String, Arc<wgpu::Texture>>,
    /// LRU order for `last_good_media`: front = least recently used.
    ///
    /// The map used to be UNBOUNDED, so a project with many media sources
    /// grew VRAM without limit — each entry is a full-resolution GPU texture
    /// (~8.3 MB at 1920×1080) that was never released.
    last_good_media_order: VecDeque<String>,
    /// The bytes of GPU texture memory currently held by `last_good_media`.
    last_good_media_bytes: usize,
    /// Primary-frame fetch failures for the CURRENT `execute` call (cleared
    /// at the start of every call). Drained via
    /// [`RenderGraphExecutor::take_fetch_failures`].
    fetch_failures: Vec<GpuFetchFailure>,
    /// Live-playback non-blocking mode. When true, `decode_and_upload` peeks
    /// via `try_get_frame` and holds last-good on a miss instead of waiting
    /// on FFmpeg. Paused stills leave this false for exact-frame behavior.
    pub live_nonblocking: bool,
    /// Live underruns for the CURRENT `execute` call (cleared at start).
    /// Drained via [`RenderGraphExecutor::take_live_underruns`].
    ///
    /// Public so the underrun telemetry can be asserted directly: a live miss
    /// is an UNDERRUN (a timing outcome), not a decode failure, and this
    /// counter is the evidence of that.
    pub live_underruns: u64,
    /// Correlated live-tick identifier (see `FrameProvider::note_live_tick`):
    /// the render worker's per-tick counter, carried into Media-node logs so
    /// a slow fetch names the worker tick it belongs to.
    live_tick: u64,
    /// Per-kind node wall times for the CURRENT `execute` call (cleared at
    /// the start of every call). Read via
    /// [`RenderGraphExecutor::last_node_timings`].
    node_timings: GpuNodeTimings,
    /// Renderer quality setting: text supersample factor (SSAA). This is a
    /// RENDERING-QUALITY concern owned by the executor — the render graph and
    /// every other subsystem never see it (Round 5 layering: scene geometry vs
    /// raster quality are separate). `1.0` = 1x; `2.0` = 2× sharper raster
    /// downsampled back to the base rect. Read from `NER_RASTER_SCALE`; the
    /// bisect default is `1.0` (flip to `2.0` for production sharpness once the
    /// bounds math is trusted).
    text_supersample: f64,
    /// Pipelines compiled during the current `execute` call (see
    /// [`GpuNodeTimings::pipeline_builds`]). Interior mutability: the pipeline
    /// builders take `&self` because a cached pipeline is shared, which is the
    /// whole point of caching them.
    pipeline_builds: std::cell::Cell<usize>,
}

/// Wipe-family kinds rendered by the parameterized Mask-Wipe Core
/// (`MASK_WIPE_FRAGMENT`). Each maps to a core `variant` + default params.
const CORE_WIPE_KINDS: &[&str] = &[
    "inset",
    "pinwheel",
    "radial-wipe",
    "spiral-boxes",
    "wedge-wipe",
    "center-split",
];

/// Maps a core-wipe kind to (variant, softness, direction, angle, bands,
/// blocks, orientation, blades, feather) defaults. User-supplied `params`
/// override these in `render_transition`.
fn mask_wipe_variant(kind: &str) -> (u32, f32, f32, f32, f32, f32, f32, f32, f32) {
    // (variant, softness, direction, angle, bands, blocks, orientation, blades, feather)
    match kind {
        "checkerboard" => (3, 0.0, 0.0, 0.0, 0.0, 50.0, 0.0, 0.0, 1.0),
        "inset" => (5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        "pinwheel" => (7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0),
        "radial-wipe" => (4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        "random-blocks" => (8, 0.0, 0.0, 0.0, 0.0, 30.0, 0.0, 0.0, 0.0),
        "random-wipe" => (9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        "spiral-boxes" => (10, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        "wedge-wipe" => (12, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        "center-split" => (14, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        // fi-/vr- aliases with no separate Preview shader: best-effort directional wipe.
        _ => (0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    }
}

/// Transform-family kinds rendered by the parameterized Transform Core.
const CORE_TRANSFORM_KINDS: &[&str] = &[
    "whip",
    "band-slide",
    "cross-zoom",
    "fi-block-motion",
    "fi-pop-motion",
    "fi-pull-motion",
    "fi-spring-motion",
    "fi-stretch-impact",
    "fi-motion-camera",
    "fi-motion-tween",
    "fi-film-roll",
    "fi-mirror-impact",
    "fi-slice",
    "fi-split-impact",
];

/// Perspective-family kinds rendered by faithful, one-shader-per-kind ports of
/// the Preview GLSL (NOT a parameterized core â€” see `shaders::PERSPECTIVE_FRAGMENT`).
/// Each entry point is the exact algorithm from `transition-shaders.ts`, so these
/// are tracked as **verified** (preview-accurate), never approximated.
const PERSPECTIVE_KINDS: &[&str] = &[
    "fi-flip-motion",
    "fi-fold-motion",
    "fi-spin-motion",
    "fi-3d-roll",
    "fi-3d-spin",
    "fi-louver",
    "fi-page-peel-impact",
];

/// Distortion-family kinds rendered by faithful, one-shader-per-kind ports of
/// the Preview GLSL (see `shaders::DISTORTION_FRAGMENT`). Each entry point is the
/// exact algorithm from `transition-shaders.ts`, so these are tracked as
/// **verified** (preview-accurate), never approximated. Kinds whose GLSL is a
/// hard cut, a uniform brightness/noise modulation, or requires a third
/// displacement texture are intentionally NOT registered here (left unsupported).
const DISTORTION_KINDS: &[&str] = &[
    "fi-glitch-2",
    "fi-blur-to-color",
    "vr-spherical-blur",
    "fi-earthquake",
    "fi-flicker",
    "fi-liquid-distortion",
    "fi-vhs-damage",
];

/// Maps a perspective kind to its WGSL entry point in `PERSPECTIVE_FRAGMENT`.
fn perspective_entry_point(kind: &str) -> &'static str {
    match kind {
        "fi-flip-motion" => "fs_fi_flip_motion",
        "fi-fold-motion" => "fs_fi_fold_motion",
        "fi-spin-motion" => "fs_fi_spin_motion",
        "fi-3d-roll" => "fs_fi_3d_roll",
        "fi-3d-spin" => "fs_fi_3d_spin",
        "fi-louver" => "fs_fi_louver",
        "fi-page-peel-impact" => "fs_fi_page_peel_impact",
        _ => "fs_fi_flip_motion",
    }
}

/// Maps a distortion kind to its WGSL entry point in `DISTORTION_FRAGMENT`.
fn distortion_entry_point(kind: &str) -> &'static str {
    match kind {
        "fi-glitch-2" => "fs_fi_glitch_2",
        "fi-blur-to-color" => "fs_fi_blur_to_color",
        "vr-spherical-blur" => "fs_vr_spherical_blur",
        "fi-earthquake" => "fs_fi_earthquake",
        "fi-flicker" => "fs_fi_flicker",
        "fi-liquid-distortion" => "fs_fi_liquid_distortion",
        "fi-vhs-damage" => "fs_fi_vhs_damage",
        _ => "fs_fi_glitch_2",
    }
}

/// Editor-exposed Overlay family kinds (canonical picker). These are faithful,
/// bespoke ports of the Preview GLSL â€” see `shaders::OVERLAY_FRAGMENT`.
const OVERLAY_KINDS: &[&str] = &["vr-chroma-leaks"];

/// Maps an overlay kind to its WGSL entry point in `OVERLAY_FRAGMENT`.
fn overlay_entry_point(kind: &str) -> &'static str {
    match kind {
        "vr-chroma-leaks" => "fs_vr_chroma_leaks",
        _ => "fs_vr_chroma_leaks",
    }
}

/// Editor-exposed Wipe-family kinds ported faithfully (bespoke per-kind GLSL).
/// See `shaders::WIPE_FRAGMENT`. These were previously on the parameterized
/// Mask-Wipe Core and are now preview-accurate.
const WIPE_KINDS: &[&str] = &[
    "checkerboard",
    "random-blocks",
    "vr-random-blocks",
    "random-wipe",
];

/// Maps a wipe kind to its WGSL entry point in `WIPE_FRAGMENT`.
fn wipe_entry_point(kind: &str) -> &'static str {
    match kind {
        "checkerboard" => "fs_checkerboard",
        "random-blocks" => "fs_random_blocks",
        "vr-random-blocks" => "fs_vr_random_blocks",
        "random-wipe" => "fs_random_wipe",
        _ => "fs_checkerboard",
    }
}

/// Maps a core-transform kind to (variant, softness/blur, direction, angle/zoom, bands).
fn transform_variant(kind: &str) -> (u32, f32, f32, f32, f32) {
    // (variant, softness, direction, angle, bands)
    match kind {
        "whip" => (2, 30.0, 1.0, 0.0, 0.0),
        "band-slide" => (3, 0.0, 0.0, 0.0, 4.0),
        "cross-zoom" => (4, 0.0, 0.0, 200.0, 0.0),
        "fi-film-roll" => (3, 0.0, 1.0, 0.0, 8.0),
        "fi-pull-motion" => (1, 0.0, 1.0, 0.0, 0.0),
        // fi-* motion kinds without a bespoke port map to a translate (slide) variant.
        _ => (0, 0.0, 0.0, 0.0, 0.0),
    }
}

/// Transform-family kinds rendered by faithful, one-shader-per-kind ports of the
/// Preview GLSL (see `shaders::TRANSFORM_TRANSITION_FRAGMENT`). Each entry point is the exact
/// algorithm from `transition-shaders.ts` â€” preview-accurate, never approximated.
const TRANSFORM_KINDS: &[&str] = &[
    "slide",
    "whip",
    "cross-zoom",
    "fi-pop-motion",
    "fi-pull-motion",
    "fi-spring-motion",
    "fi-stretch-impact",
    "fi-motion-camera",
    "fi-motion-tween",
    "fi-film-roll",
    "fi-mirror-impact",
    "fi-slice",
    "fi-split-impact",
    "fi-block-motion",
];

/// Maps a transform kind to its WGSL entry point in `TRANSFORM_TRANSITION_FRAGMENT`.
fn transform_entry_point(kind: &str) -> &'static str {
    match kind {
        "slide" => "fs_slide",
        "whip" => "fs_whip",
        "cross-zoom" => "fs_cross_zoom",
        "fi-pop-motion" => "fs_fi_pop_motion",
        "fi-pull-motion" => "fs_fi_pull_motion",
        "fi-spring-motion" => "fs_fi_spring_motion",
        "fi-stretch-impact" => "fs_fi_stretch",
        "fi-motion-camera" => "fs_fi_motion_camera",
        "fi-motion-tween" => "fs_fi_motion_tween",
        "fi-film-roll" => "fs_fi_film_roll",
        "fi-mirror-impact" => "fs_fi_mirror_impact",
        "fi-slice" => "fs_fi_slice",
        "fi-split-impact" => "fs_fi_split_impact",
        "fi-block-motion" => "fs_fi_block_motion",
        "fi-stretch-wipe" => "fs_fi_stretch_wipe",
        "fi-panel-wipe" => "fs_fi_panel_wipe",
        "fi-plateau-wipe" => "fs_fi_plateau_wipe",
        "fi-shape-flow" => "fs_fi_shape_flow",
        "fi-wave-impact" => "fs_fi_wave",
        "vr-gradient-wipe" => "fs_fi_vr_gradient_wipe",
        "vr-iris-wipe" => "fs_fi_vr_iris_wipe",
        "fi-burn-chroma" => "fs_fi_burn_chroma",
        "fi-star-wipe-impact" => "fs_fi_star_wipe",
        "fi-typewriter-impact" => "fs_fi_typewriter",
        "fi-chaos" => "fs_fi_chaos",
        _ => "fs_slide",
    }
}

impl RenderGraphExecutor {
    pub fn new(device: GpuDevice) -> Self {
        let sampler = device.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("default_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            device,
            shaders: ShaderCache::new(),
            readback_ring: ReadbackRing::new(),
            sampler,
            font_store: std::sync::Arc::new(ner_evaluation::text_renderer::FontStore::new()),
            copy_pipeline: None,
            transform_pipeline: None,
            crop_pipeline: None,
            dissolve_pipeline: None,
            additive_dissolve_pipeline: None,
            push_pipeline: None,
            slide_pipeline: None,
            wipe_pipeline: None,
            iris_circle_pipeline: None,
            iris_box_pipeline: None,
            clock_wipe_pipeline: None,
            dip_to_black_pipeline: None,
            dip_to_white_pipeline: None,
            star_pipeline: None,
            page_peel_pipeline: None,
            page_turn_pipeline: None,
            iris_diamond_pipeline: None,
            iris_cross_pipeline: None,
            non_additive_dissolve_pipeline: None,
            film_dissolve_pipeline: None,
            fi_mosaic_impact_pipeline: None,
            mask_wipe_pipeline: None,
            transform_core_pipeline: None,
            mask_pipeline: None,
            mask_zero: None,
            over_blend_pipeline: None,
            composite_pipeline: None,
            grading_pipeline: None,
            effect_pipelines: HashMap::new(),
            perspective_pipelines: HashMap::new(),
            distortion_pipelines: HashMap::new(),
            overlay_pipelines: HashMap::new(),
            wipe_pipelines: HashMap::new(),
            transform_pipelines: HashMap::new(),
            cancellation: None,
            debug_first_frame: false,
            last_good_media: HashMap::new(),
            last_good_media_order: VecDeque::new(),
            last_good_media_bytes: 0,
            fetch_failures: Vec::new(),
            live_nonblocking: false,
            live_underruns: 0,
            live_tick: 0,
            pipeline_builds: std::cell::Cell::new(0),
            node_timings: GpuNodeTimings::default(),
            text_supersample: {
                // Bisect default is 1.0 (see field doc). Override via env for
                // production SSAA quality (e.g. `NER_RASTER_SCALE=2`).
                std::env::var("NER_RASTER_SCALE")
                    .ok()
                    .and_then(|v| v.parse::<f64>().ok())
                    .filter(|s| *s > 0.0)
                    .unwrap_or(1.0)
            },
        }
    }

    /// Set a cancellation cancel. When cancelled, execute() will bail early.
    pub fn set_cancel_token(&mut self, cancel: tokio_util::sync::CancellationToken) {
        self.cancellation = Some(cancel);
    }

    /// Set the font store used for CPU text rasterization. Text nodes are
    /// rasterized on CPU and uploaded as GPU textures; the executor never
    /// computes layout itself.
    pub fn set_font_store(
        &mut self,
        store: std::sync::Arc<ner_evaluation::text_renderer::FontStore>,
    ) {
        self.font_store = store;
    }

    /// Check whether execution has been cancelled.
    fn is_cancelled(&self) -> bool {
        self.cancellation
            .as_ref()
            .map_or(false, |t| t.is_cancelled())
    }

    /// Store the render worker's per-tick counter for correlated logging.
    pub fn set_live_tick(&mut self, tick: u64) {
        self.live_tick = tick;
    }

    /// Record a failed primary-frame media fetch. Called at every
    /// hold-last-good / blank-fallback site in `decode_and_upload`, next to
    /// the `[MEDIA_DECODE]` log line, so the record and the log can never
    /// disagree about what failed.
    ///
    /// `node_id` is carried so a shared-`src` transition attributes the miss to
    /// the Media node that actually failed, not to whichever clip happens to
    /// share the source.
    fn record_fetch_failure(
        &mut self,
        node_id: &str,
        src: &str,
        local_time_ms: f64,
        reason: GpuFetchFailureReason,
    ) {
        self.fetch_failures.push(GpuFetchFailure {
            node_id: node_id.to_string(),
            src: src.to_string(),
            local_time_ms,
            reason,
        });
    }

    /// Drain the current `execute` call's fetch failures (clears the record).
    /// Empty when the last execution fetched cleanly. The pipeline converts
    /// these into the shared failure type so stills can fail loudly on GPU
    /// frames exactly like they do on CPU frames.
    pub fn take_fetch_failures(&mut self) -> Vec<GpuFetchFailure> {
        std::mem::take(&mut self.fetch_failures)
    }

    /// Drain the current `execute` call's live-underrun count (clears it).
    pub fn take_live_underruns(&mut self) -> u64 {
        std::mem::replace(&mut self.live_underruns, 0)
    }

    /// Per-kind node wall times accumulated by the last `execute` call.
    /// `Copy` out: the caller owns the snapshot, the executor keeps counting.
    pub fn last_node_timings(&self) -> GpuNodeTimings {
        self.node_timings
    }

    pub fn execute(
        &mut self,
        graph: &RenderGraph,
        frame_providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        _exec_idx: usize,
    ) -> Result<Vec<u8>> {
        // SUBSYSTEM PROBE: GPU ENTER (frame 0 only)
        if frame_idx == 0 {
            tracing::info!("[DIAG] frame=0 GPU ENTER");
        }
        self.debug_first_frame = frame_idx == 0;
        // A new execution owns a new failure record: last frame's holds must
        // not leak into this frame's fail-loudly verdict. Same for the
        // per-kind node timings below.
        self.fetch_failures.clear();
        self.live_underruns = 0;
        self.pipeline_builds.set(0);
        self.node_timings = GpuNodeTimings::default();

        validate::validate(graph)?;
        {
            let kinds: Vec<&str> = graph
                .nodes
                .iter()
                .map(|n| match n {
                    RenderNode::SolidColor { .. } => "SolidColor",
                    RenderNode::Transform { .. } => "Transform",
                    RenderNode::Composite { .. } => "Composite",
                    RenderNode::EffectStack { .. } => "EffectStack",
                    RenderNode::Output { .. } => "Output",
                    _ => "Other",
                })
                .collect();
            tracing::info!(
                "[GRAPH_EXEC] nodes={:?} output={}",
                kinds,
                graph.output_node
            );
        }

        if self.device.is_lost() {
            if frame_idx == 0 {
                tracing::info!("[DIAG] frame=0 GPU EXIT error=device_lost");
            }
            anyhow::bail!("GPU device lost");
        }

        if self.is_cancelled() {
            if frame_idx == 0 {
                tracing::info!("[DIAG] frame=0 GPU EXIT error=cancelled");
            }
            anyhow::bail!("GPU execution cancelled");
        }

        let node_map: HashMap<&str, &RenderNode> =
            graph.nodes.iter().map(|n| (n.node_id(), n)).collect();
        let sorted = topological_order(graph)?;

        let mut outputs: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();

        for (exec_idx, &node_id) in sorted.iter().enumerate() {
            if self.is_cancelled() {
                if frame_idx == 0 {
                    tracing::info!("[DIAG] frame=0 GPU EXIT error=cancelled_in_loop");
                }
                anyhow::bail!("GPU execution cancelled");
            }
            let node = node_map[node_id];
            let texture =
                self.execute_node(node, &outputs, graph, frame_providers, frame_idx, exec_idx)?;
            outputs.insert(node_id.to_string(), texture);
        }

        let output_texture = outputs
            .get(graph.output_node.as_str())
            .context("Output node produced no texture")?;

        // Presentation span: GPU→CPU readback of the composited frame. Timed
        // explicitly because it is the one cost every GPU frame pays that no
        // graph node owns — without this it hides inside the frame total.
        let t_readback = std::time::Instant::now();
        let rgba = self.readback_texture(
            output_texture,
            graph.frame_width,
            graph.frame_height,
            frame_idx,
        )?;
        self.node_timings.readback_us += t_readback.elapsed().as_micros() as u64;
        self.node_timings.pipeline_builds = self.pipeline_builds.get();

        // Into the shared performance registry: this frame's pipeline builds
        // and its live decode underruns. Both are the numbers that separate
        // "the GPU is slow" from "this frame compiled a shader" and from "the
        // decoder was not ready".
        {
            let perf = ner_protocol::perf::perf();
            if self.node_timings.pipeline_builds > 0 {
                perf.pipelines_built(self.node_timings.pipeline_builds as u64);
            }
            if self.live_underruns > 0 {
                perf.live_underruns(self.live_underruns as u64);
            }
        }

        // GPU outlier attribution. A frame that takes hundreds of
        // milliseconds has exactly three possible causes: this frame compiled
        // pipeline variants (first use of an effect/transition variant), a
        // provider decode ran inside a Media/Transition node (already in
        // `media_us`/`transition_us`), or the GPU itself stalled. The first
        // two are named by the numbers below; only a build-free, decode-free
        // outlier is a genuine GPU/sync signal, and the line says so instead
        // of letting "GPU=452ms" imply hardware guilt.
        let total_us = self.node_timings.media_us
            + self.node_timings.effect_us
            + self.node_timings.transition_us
            + self.node_timings.composite_us
            + self.node_timings.grading_us
            + self.node_timings.readback_us
            + self.node_timings.other_us;
        if total_us > 100_000 || self.node_timings.pipeline_builds > 0 {
            let decode_us = self.node_timings.media_us + self.node_timings.transition_us;
            if self.node_timings.pipeline_builds > 0 {
                tracing::info!(
                    "[GPU_PREPARE] frame={} pipeline_builds={} (first-use shader/pipeline compile; warm_pipelines() moves this off playback)",
                    frame_idx,
                    self.node_timings.pipeline_builds,
                );
            }
            if total_us > 100_000 {
                tracing::info!(
                    "[GPU_SLOW_FRAME] frame={} total_us={} decode_us={} pipeline_builds={} effect_us={} composite_us={} readback_us={} other_us={}",
                    frame_idx,
                    total_us,
                    decode_us,
                    self.node_timings.pipeline_builds,
                    self.node_timings.effect_us,
                    self.node_timings.composite_us,
                    self.node_timings.readback_us,
                    self.node_timings.other_us,
                );
            }
        }

        // Forensic: record the GPU composited full frame (after readback).
        if let Some(f) = ner_forensic::forensic() {
            if f.should_capture(frame_idx) {
                f.record_rgba(
                    "composite",
                    ner_forensic::StageKind::Composite,
                    frame_idx,
                    &graph.output_node,
                    &rgba,
                    graph.frame_width,
                    graph.frame_height,
                    None,
                );

                // Record the text region cropped out of the GPU readback at each
                // Text node's `bounds`, keyed by the same node_id as `cpu_raster`,
                // so the forensic pair `cpu_raster â†” gpu_readback` diffs the CPU
                // rasterized text against what actually landed in the frame.
                for node in &graph.nodes {
                    if let RenderNode::Text {
                        node_id, bounds, ..
                    } = node
                    {
                        if let Some((crop, cw, ch)) =
                            crop_rgba(&rgba, graph.frame_width, graph.frame_height, *bounds)
                        {
                            f.record_rgba(
                                "gpu_readback",
                                ner_forensic::StageKind::GpuReadback,
                                frame_idx,
                                node_id,
                                &crop,
                                cw,
                                ch,
                                None,
                            );
                        }
                    }
                }
            }
        }
        if frame_idx == 0 {
            let total_pixels = rgba.len() / 4;
            let mut r_min = 255u8;
            let mut r_max = 0u8;
            let mut g_min = 255u8;
            let mut g_max = 0u8;
            let mut b_min = 255u8;
            let mut b_max = 0u8;
            let mut a_min = 255u8;
            let mut a_max = 0u8;
            let mut rgba_zero = 0u32;
            let mut alpha_nonzero = 0u32;
            let mut luminance_sum = 0u64;
            for chunk in rgba.chunks_exact(4) {
                let (r, g, b, a) = (chunk[0], chunk[1], chunk[2], chunk[3]);
                if r < r_min {
                    r_min = r;
                }
                if r > r_max {
                    r_max = r;
                }
                if g < g_min {
                    g_min = g;
                }
                if g > g_max {
                    g_max = g;
                }
                if b < b_min {
                    b_min = b;
                }
                if b > b_max {
                    b_max = b;
                }
                if a < a_min {
                    a_min = a;
                }
                if a > a_max {
                    a_max = a;
                }
                if r == 0 && g == 0 && b == 0 && a == 0 {
                    rgba_zero += 1;
                }
                if a > 0 {
                    alpha_nonzero += 1;
                }
                luminance_sum += (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) as u64;
            }
            let zero_pct = (rgba_zero as f64 / total_pixels as f64) * 100.0;
            let alpha_pct = (alpha_nonzero as f64 / total_pixels as f64) * 100.0;
            let avg_lum = luminance_sum as f64 / total_pixels as f64;
            tracing::info!(
                "[GPU_PIXELS] frame=0 pixels={} rgba_zero={:.2}% alpha_nonzero={:.2}% R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}] avg_luminance={:.1}",
                total_pixels, zero_pct, alpha_pct, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max, avg_lum
            );
        }
        Ok(rgba)
    }

    fn execute_node(
        &mut self,
        node: &RenderNode,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        graph: &RenderGraph,
        frame_providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        exec_idx: usize,
    ) -> Result<Arc<wgpu::Texture>> {
        let (kind, node_id) = match node {
            RenderNode::Media { node_id, .. } => ("Media", node_id.as_str()),
            RenderNode::Copy { node_id, .. } => ("Copy", node_id.as_str()),
            RenderNode::SolidColor { node_id, .. } => ("SolidColor", node_id.as_str()),
            RenderNode::Shape { node_id, .. } => ("Shape", node_id.as_str()),
            RenderNode::Transform { node_id, .. } => ("Transform", node_id.as_str()),
            RenderNode::Crop { node_id, .. } => ("Crop", node_id.as_str()),
            RenderNode::EffectStack { node_id, .. } => ("EffectStack", node_id.as_str()),
            RenderNode::Transition { node_id, .. } => ("Transition", node_id.as_str()),
            RenderNode::Composite { node_id, .. } => ("Composite", node_id.as_str()),
            RenderNode::Adjustment { node_id, .. } => ("Adjustment", node_id.as_str()),
            RenderNode::MaskNode { node_id, .. } => ("MaskNode", node_id.as_str()),
            RenderNode::GlobalGrading { node_id, .. } => ("GlobalGrading", node_id.as_str()),
            RenderNode::Output { node_id, .. } => ("Output", node_id.as_str()),
            RenderNode::Text { node_id, .. } => ("Text", node_id.as_str()),
        };

        // DIAGNOSTIC: Log execution intent before calling execute_node_inner
        if frame_idx == 0 {
            tracing::info!(
                "[NODE_EXEC_BEGIN] frame={} exec={} node={} kind={}",
                frame_idx,
                exec_idx,
                node_id,
                kind,
            );
        }

        let node_start = std::time::Instant::now();
        let result =
            self.execute_node_inner(node, previous, graph, frame_providers, frame_idx, exec_idx);
        let node_elapsed = node_start.elapsed();
        let node_elapsed_ms = node_elapsed.as_millis();
        // Per-kind accumulation (µs) for the frame summary: without this the
        // pipeline reports zeroed stages on the GPU path and a summary can
        // show `decode=0.0` while a Media node waited hundreds of ms.
        // `Instant` reads here cost ~20ns against ms-scale nodes — noise.
        let node_us = node_elapsed.as_micros() as u64;
        let accum = &mut self.node_timings;
        match kind {
            "Media" => accum.media_us += node_us,
            "EffectStack" | "Adjustment" | "MaskNode" => accum.effect_us += node_us,
            "Transition" => accum.transition_us += node_us,
            "Composite" => accum.composite_us += node_us,
            "GlobalGrading" => accum.grading_us += node_us,
            _ => accum.other_us += node_us,
        }

        // PER-NODE TIMING: log every 15 frames (frame 0 always)
        if frame_idx == 0 || frame_idx % 15 == 0 {
            let status = if result.is_ok() { "OK" } else { "FAIL" };
            tracing::info!(
                "[NODE_TIMING] frame={} exec={} node={} kind={} ms={} status={}",
                frame_idx,
                exec_idx,
                node_id,
                kind,
                node_elapsed_ms,
                status,
            );
        }

        // DIAGNOSTIC: Log execution outcome after execute_node_inner returns
        if frame_idx == 0 {
            match &result {
                Ok(_) => {
                    tracing::info!(
                        "[NODE_EXEC_END] frame={} exec={} node={} status=OK",
                        frame_idx,
                        exec_idx,
                        node_id,
                    );
                }
                Err(err) => {
                    tracing::error!(
                        "[NODE_EXEC_END] frame={} exec={} node={} status=FAIL error={:?}",
                        frame_idx,
                        exec_idx,
                        node_id,
                        err,
                    );
                }
            }

            // DIAGNOSTIC: Texture flow â€” log input nodes and output size
            if let Ok(ref tex) = result {
                let s = tex.size();
                let input_info = match node {
                    RenderNode::Media { .. }
                    | RenderNode::SolidColor { .. }
                    | RenderNode::Shape { .. }
                    | RenderNode::Text { .. } => "input=NONE".to_string(),
                    RenderNode::Copy { input, .. }
                    | RenderNode::Transform { input, .. }
                    | RenderNode::Crop { input, .. }
                    | RenderNode::EffectStack { input, .. }
                    | RenderNode::MaskNode { input, .. }
                    | RenderNode::Output { input, .. }
                    | RenderNode::Adjustment { input, .. }
                    | RenderNode::GlobalGrading { input, .. } => {
                        format!("input_node={}", input.node_id)
                    }
                    RenderNode::Transition {
                        input_a, input_b, ..
                    } => format!("input_nodes=[{}, {}]", input_a.node_id, input_b.node_id),
                    RenderNode::Composite { layers, .. } => {
                        let ids: Vec<&str> =
                            layers.iter().map(|l| l.input.node_id.as_str()).collect();
                        format!("input_nodes=[{}]", ids.join(", "))
                    }
                };
                tracing::info!(
                    "[TEX_FLOW] frame=0 exec={} node={} kind={} {} output_w={} output_h={}",
                    exec_idx,
                    node_id,
                    kind,
                    input_info,
                    s.width,
                    s.height,
                );
            }
        }

        // Stage 8: GPU Node logging
        if diag_enabled() && should_log_frame(frame_idx) {
            let status = match &result {
                Ok(_) => "SUCCESS",
                Err(_) => "FAIL",
            };
            tracing::info!(
                "[GPU] #{} {} ({}) frame={} Status: {}",
                exec_idx,
                kind,
                node_id,
                frame_idx,
                status,
            );

            // Stage 10: Texture checkpoint after successful node execution
            if let Ok(ref tex) = result {
                let size = tex.size();
                let buf_size = (size.width * size.height * 4) as usize;
                // Only log texture stats for non-trivial textures
                if buf_size > 0 && buf_size < 100_000_000 {
                    // Readback is expensive, so we only log the final output texture stats
                    // For intermediate textures, we log the size only
                    tracing::info!(
                        "[GPU] Texture: frame={} node={} checkpoint=After {} size={}x{}",
                        frame_idx,
                        node_id,
                        kind,
                        size.width,
                        size.height,
                    );
                }
            }
        }

        result
    }

    fn execute_node_inner(
        &mut self,
        node: &RenderNode,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        graph: &RenderGraph,
        frame_providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        _exec_idx: usize,
    ) -> Result<Arc<wgpu::Texture>> {
        match node {
            RenderNode::Media {
                node_id,
                src,
                provider_key,
                local_time_ms,
                width,
                height,
            } => self.decode_and_upload(
                node_id,
                src,
                provider_key,
                *local_time_ms,
                *width,
                *height,
                frame_providers,
                frame_idx,
            ),
            RenderNode::Copy { node_id, input } => self.render_copy(node_id, input, previous),
            RenderNode::SolidColor {
                node_id,
                color,
                width,
                height,
                ..
            } => {
                tracing::info!(
                    "[SOLID_COLOR] node={} rgba=[{:.2},{:.2},{:.2},{:.2}] width={} height={}",
                    node_id,
                    color[0],
                    color[1],
                    color[2],
                    color[3],
                    width,
                    height,
                );
                self.create_solid_color(node_id, *color, *width, *height, 0.0)
            }
            RenderNode::Shape {
                node_id,
                color,
                border_radius_norm,
                width,
                height,
            } => {
                tracing::info!(
                    "[SHAPE] node={} rgba=[{:.2},{:.2},{:.2},{:.2}] width={} height={} radius={:.2}",
                    node_id, color[0], color[1], color[2], color[3], width, height, border_radius_norm,
                );
                self.create_solid_color(node_id, *color, *width, *height, *border_radius_norm)
            }

            RenderNode::Transform {
                node_id,
                input,
                x,
                y,
                scale_x,
                scale_y,
                rotate,
                anchor_x,
                anchor_y,
                flip_x,
                flip_y,
                source_width,
                source_height,
            } => {
                let tex = self.render_transform(
                    node_id,
                    input,
                    *x,
                    *y,
                    *scale_x,
                    *scale_y,
                    *rotate,
                    *anchor_x,
                    *anchor_y,
                    *flip_x,
                    *flip_y,
                    *source_width,
                    *source_height,
                    previous,
                    frame_idx,
                )?;
                if let Some(f) = ner_forensic::forensic() {
                    if f.should_capture(frame_idx) {
                        let (tw, th) = (tex.size().width, tex.size().height);
                        if let Ok(pixels) = self.readback_texture(&tex, tw, th, frame_idx) {
                            f.record_rgba(
                                "gpu_transform",
                                ner_forensic::StageKind::Transform,
                                frame_idx,
                                node_id,
                                &pixels,
                                tw,
                                th,
                                None,
                            );
                        }
                    }
                }
                Ok(tex)
            }

            RenderNode::Crop {
                node_id,
                input,
                top,
                right,
                bottom,
                left,
            } => self.render_crop(node_id, input, *top, *right, *bottom, *left, previous),

            RenderNode::EffectStack {
                node_id,
                input,
                effects,
            } => self.render_effect_stack(node_id, input, effects, previous),

            RenderNode::Transition {
                node_id,
                input_a,
                input_b,
                progress,
                kind,
                params,
            } => {
                self.render_transition(node_id, input_a, input_b, *progress, kind, params, previous)
            }

            RenderNode::Composite { node_id, layers } => {
                let tex = self.render_composite(
                    node_id,
                    layers,
                    previous,
                    graph.frame_width,
                    graph.frame_height,
                    frame_idx,
                    graph.background_color,
                )?;
                if let Some(f) = ner_forensic::forensic() {
                    if f.should_capture(frame_idx) {
                        if let Ok(pixels) = self.readback_texture(
                            &tex,
                            graph.frame_width,
                            graph.frame_height,
                            frame_idx,
                        ) {
                            f.record_rgba(
                                "gpu_composite",
                                ner_forensic::StageKind::Composite,
                                frame_idx,
                                node_id,
                                &pixels,
                                graph.frame_width,
                                graph.frame_height,
                                None,
                            );
                        }
                    }
                }
                Ok(tex)
            }

            RenderNode::Adjustment {
                node_id,
                input,
                effects,
                opacity,
            } => self.render_adjustment(
                node_id,
                input,
                effects,
                *opacity,
                previous,
                graph.frame_width,
                graph.frame_height,
            ),

            RenderNode::Text {
                node_id,
                typography,
                position_x,
                position_y,
                opacity,
                bounds,
                ..
            } => self.render_text_node(
                node_id,
                typography,
                *position_x,
                *position_y,
                *opacity,
                *bounds,
                graph,
                frame_idx,
            ),

            RenderNode::MaskNode {
                node_id,
                input,
                masks,
            } => self.render_mask(
                node_id,
                input,
                masks,
                previous,
                graph.frame_width,
                graph.frame_height,
            ),

            RenderNode::GlobalGrading {
                node_id,
                input,
                params,
            } => self.render_global_grading(node_id, input, params, previous),

            RenderNode::Output { node_id, input } => self.render_copy(node_id, input, previous),
        }
    }

    // â”€â”€ Low-level helpers â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    fn shader(&self, name: &str) -> Result<&wgpu::ShaderModule> {
        self.shaders.get(name).with_context(|| {
            format!(
                "Shader '{}' not found â€” compilation may have failed",
                name
            )
        })
    }

    fn create_render_target(
        &self,
        width: u32,
        height: u32,
        label: &str,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let w = width.max(1);
        let h = height.max(1);
        let limit = self.device.limits.max_texture_dimension_2d;
        if w > limit || h > limit {
            tracing::warn!(
                "[GPU] Texture {}x{} exceeds device limit {} â€” clamping",
                w,
                h,
                limit,
            );
        }
        let w = w.min(limit).max(1);
        let h = h.min(limit).max(1);
        let size = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let texture = self.device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::COPY_SRC
                | TextureUsages::COPY_DST,
            view_formats: &[TextureFormat::Rgba8UnormSrgb],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Upload CPU RGBA data to a GPU texture, padding each row to the 256-byte
    /// alignment required by WebGPU `write_texture` (the same padding used by
    /// `readback_texture`). When the source row width is already aligned the
    /// data is written tightly-packed with no copy; otherwise a padded CPU
    /// copy is built so the declared `bytes_per_row` matches the buffer layout.
    ///
    /// `label` is used only for diagnostics; it never affects the upload.
    fn write_texture_aligned(
        &self,
        texture: &wgpu::Texture,
        data: &[u8],
        width: u32,
        height: u32,
        label: &str,
    ) {
        let row_bytes = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_row_bytes = ((row_bytes + align - 1) / align) * align;

        if padded_row_bytes != row_bytes {
            // The CPU buffer must be laid out with the same padding we declare,
            // otherwise every row after the first would be read at a wrong offset.
            let mut padded = vec![0u8; (padded_row_bytes * height) as usize];
            for (row, dst) in padded.chunks_mut(padded_row_bytes as usize).enumerate() {
                let src_off = row * row_bytes as usize;
                let end = (src_off + row_bytes as usize).min(data.len());
                if src_off < end {
                    dst[..end - src_off].copy_from_slice(&data[src_off..end]);
                }
            }
            if diag_enabled() {
                tracing::info!(
                    "[GPU] write_texture_aligned: {} {}x{} row_bytes={} padded_to={}",
                    label,
                    width,
                    height,
                    row_bytes,
                    padded_row_bytes,
                );
            }
            self.device.queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &padded,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row_bytes),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            return;
        }

        self.device.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Write a CPU RGBA buffer to disk as a PNG (diagnostics only).
    fn dump_png_diag(label: &str, rgba: &[u8], width: u32, height: u32) {
        if !diag_enabled() {
            return;
        }
        let dir = std::env::current_dir()
            .unwrap_or_default()
            .join("diag_dump");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!("[DIAG] failed to create diag_dump dir: {:?}", e);
            return;
        }
        let path = dir.join(format!("{}.png", label));
        match image::save_buffer(
            &path,
            rgba,
            width.max(1),
            height.max(1),
            image::ColorType::Rgba8,
        ) {
            Ok(()) => tracing::info!("[DIAG] wrote {}", path.display()),
            Err(e) => tracing::warn!("[DIAG] failed to write {}: {:?}", path.display(), e),
        }
    }

    fn run_fullscreen_pass(
        &self,
        pipeline: &wgpu::RenderPipeline,
        target_view: &wgpu::TextureView,
        bind_group: &wgpu::BindGroup,
        _width: u32,
        _height: u32,
    ) {
        let mut encoder = self
            .device
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("fullscreen_pass"),
            });

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fullscreen_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            rpass.set_pipeline(pipeline);
            rpass.set_bind_group(0, bind_group, &[]);
            rpass.draw(0..6, 0..1);
        }

        self.device.queue.submit(Some(encoder.finish()));
    }

    /// Build a common fullscreen pipeline with given vertex/fragment modules.
    fn build_fullscreen_pipeline(
        &self,
        label: &str,
        vert_module: &wgpu::ShaderModule,
        frag_module: &wgpu::ShaderModule,
        entry_point: &str,
        layout: &wgpu::BindGroupLayout,
    ) -> wgpu::RenderPipeline {
        // Counted so a slow frame can be attributed to "this frame compiled
        // N pipeline variants" rather than to the GPU hardware. Compiled once
        // per variant per executor, cached in the maps above. Each build is
        // logged with its variant name and wall time (Task 1/3): a 452 ms
        // GPU outlier is only "shader compile" if a build line of matching
        // size exists next to it — otherwise the cause is sync or upload.
        self.pipeline_builds.set(self.pipeline_builds.get() + 1);
        let build_t0 = std::time::Instant::now();
        let pipeline_layout =
            self.device
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(&format!("{}_layout", label)),
                    bind_group_layouts: &[layout],
                    push_constant_ranges: &[],
                });
        let pipeline = self.device
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: vert_module,
                    entry_point: "vs_fullscreen_quad",
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: frag_module,
                    entry_point,
                    targets: &[Some(wgpu::ColorTargetState {
                        format: TextureFormat::Rgba8UnormSrgb,
                        blend: Some(wgpu::BlendState {
                            // Fullscreen passes render onto freshly-cleared targets
                            // (load = Clear(0,0,0,0)) and every fragment shader below
                            // computes the *complete* output pixel â€” i.e. the non-
                            // premultiplied color AND alpha â€” and writes it back as
                            // straight (non-premultiplied) data. Examples:
                            //   fs_transform / fs_composite / fs_crop / fs_copy / fs_effect
                            //   fs_mask       returns vec4(color.rgb, color.a * coverage)
                            //   fs_dissolve   returns mix(color_a, color_b, progress)
                            //
                            // A source-over blend here would premultiply that result by
                            // its own alpha on the cleared target, corrupting any pixel
                            // with alpha < 1 â€” e.g. a half-alpha glyph edge written as
                            // 0.5*0.5 = 0.25 instead of 0.5 (the transform parity bug).
                            // The CPU renderer also emits straight-alpha data and
                            // composites source-over by hand in linear space, so a
                            // no-op (replace) blend keeps the two backends bit-close.
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::Zero,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::Zero,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
            });
        let build_us = build_t0.elapsed().as_micros() as u64;
        tracing::info!(
            target: "native_preview",
            live_tick = self.live_tick,
            variant = label,
            entry = entry_point,
            build_us = build_us,
            "[GPU] pipeline first-use compile",
        );
        pipeline
    }

    // â”€â”€ Copy pipeline â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    /// Premultiplied source-over blend: out = src + dst * (1 - src.a).
    /// Used to composite a masked effect contribution (premultiplied by its
    /// coverage, as produced by the mask pipeline) over the un-masked input â€”
    /// i.e. `output = mix(input, effect(input), maskCoverage)`.
    fn create_over_blend_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("over_blend_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ =
            self.shaders
                .get_or_compile(&self.device.device, "copy_frag", shaders::COPY_FRAGMENT);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("copy_frag")?;
        let pipeline_layout =
            self.device
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("over_blend_pipeline_layout"),
                    bind_group_layouts: &[&layout],
                    push_constant_ranges: &[],
                });
        let pipe = self
            .device
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("over_blend_pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: vert,
                    entry_point: "vs_fullscreen_quad",
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: frag,
                    entry_point: "fs_copy",
                    targets: &[Some(wgpu::ColorTargetState {
                        format: TextureFormat::Rgba8UnormSrgb,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
            });
        self.over_blend_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    /// Blend a masked (premultiplied) effect output over the un-masked input:
    /// copy `pre` into a fresh target, then source-over `effected_masked`
    /// onto it with a load-op pass.
    fn over_blend_composite(
        &mut self,
        node_id: &str,
        i: usize,
        pre: &wgpu::Texture,
        effected_masked: &Arc<wgpu::Texture>,
        w: u32,
        h: u32,
    ) -> Result<wgpu::Texture> {
        if self.over_blend_pipeline.is_none() {
            self.create_over_blend_pipeline()?;
        }
        let over_pair = self
            .over_blend_pipeline
            .as_ref()
            .context("Over-blend pipeline not created")?
            .clone();
        let copy_pair = self.copy_pipeline()?.clone();

        // 1. Copy the pre-effect input into the composite target (replace blend).
        let (target, target_view) =
            self.create_render_target(w, h, &format!("fxmask_out_{}_{}", node_id, i));
        {
            let pair = &copy_pair;
            let pre_view = pre.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("fxmask_copy_bg_{}_{}", node_id, i)),
                    layout: &pair.1,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&pre_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                });
            self.run_fullscreen_pass(&pair.0, &target_view, &bg, w, h);
        }

        // 2. Premultiplied source-over of the masked contribution (load pass).
        let src_view = effected_masked.create_view(&wgpu::TextureViewDescriptor::default());
        let bg = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("fxmask_over_bg_{}_{}", node_id, i)),
                layout: &over_pair.1,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
        self.run_blended_load_pass(&over_pair.0, &target_view, &bg, w, h);
        Ok(target)
    }

    fn run_blended_load_pass(
        &self,
        pipeline: &wgpu::RenderPipeline,
        target_view: &wgpu::TextureView,
        bind_group: &wgpu::BindGroup,
        _width: u32,
        _height: u32,
    ) {
        let mut encoder = self
            .device
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("blended_load_pass"),
            });
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blended_load_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rpass.set_pipeline(pipeline);
            rpass.set_bind_group(0, bind_group, &[]);
            rpass.draw(0..6, 0..1);
        }
        self.device.queue.submit(Some(encoder.finish()));
    }

    fn copy_pipeline(&mut self) -> Result<Arc<PipelinePair>> {
        if let Some(ref arc) = self.copy_pipeline {
            return Ok(arc.clone());
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("copy_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
        // Compile shaders sequentially to avoid double &mut borrow on self.shaders
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ =
            self.shaders
                .get_or_compile(&self.device.device, "copy_frag", shaders::COPY_FRAGMENT);
        // Retrieve cached references with immutable borrow
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("copy_frag")?;
        let pipe = self.build_fullscreen_pipeline("copy_pipeline", vert, frag, "fs_copy", &layout);
        let pair = Arc::new((pipe, layout));
        self.copy_pipeline = Some(pair.clone());
        Ok(pair)
    }

    // â”€â”€ Node handlers â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    fn decode_and_upload(
        &mut self,
        node_id: &str,
        src: &str,
        provider_key: &str,
        local_time_ms: f64,
        width: f32,
        height: f32,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
    ) -> Result<Arc<wgpu::Texture>> {
        let w = width.max(1.0) as u32;
        let h = height.max(1.0) as u32;
        // Stable per-clip identity for the held (last-good) frame. The
        // graph's node ids are POSITIONAL, so they are NOT a valid hold key.
        let hold_key = media_hold_key(provider_key, node_id);

        // Stage 1: Provider lookup — hold last good frame on failure so
        // transition-window dead-zone seeks show real content, not black.
        //
        // Lookup is by the opaque `provider_key` (the decoder CURSOR identity);
        // `src` is the canonical file identity used for attribution. The `src`
        // fallback keeps unmigrated snapshots/tests working and is logged so an
        // incomplete migration is visible rather than silent.
        let provider = match providers.get(provider_key).or_else(|| {
            if provider_key != src {
                tracing::debug!(
                    target: "native_preview",
                    node = node_id,
                    src = src,
                    provider_key = provider_key,
                    "media-provider-key-miss (falling back to src lookup)",
                );
            }
            providers.get(src)
        }) {
            Some(p) => {
                if frame_idx == 0 || frame_idx % 60 == 0 {
                    tracing::info!(
                        "[MEDIA_DECODE] node={} src={} provider_found=true frame={}",
                        node_id,
                        src,
                        frame_idx,
                    );
                }
                p
            }
            None => {
                // Loud on every occurrence (was frame_idx==0 only — hid transition failures).
                if let Some(cached) = self.last_good_media_for(&hold_key) {
                    tracing::error!(
                        "[MEDIA_DECODE] node={} src={} frame={} provider_missing — holding last good frame ({}x{})",
                        node_id, src, frame_idx, cached.size().width, cached.size().height,
                    );
                    self.record_fetch_failure(
                        node_id,
                        src,
                        local_time_ms,
                        GpuFetchFailureReason::ProviderNotFound,
                    );
                    return Ok(cached);
                }
                let available: Vec<&str> = providers.keys().map(|k| k.as_str()).collect();
                tracing::error!(
                    "[MEDIA_DECODE] node={} src={} frame={} provider_found=false provider_count={} available={:?} fallback=create_blank_texture reason=provider_not_found",
                    node_id, src, frame_idx, providers.len(), available,
                );
                self.record_fetch_failure(
                    node_id,
                    src,
                    local_time_ms,
                    GpuFetchFailureReason::ProviderNotFound,
                );
                return self.create_blank_texture(w, h);
            }
        };

        // Stage 2: Decode result — hold last good on error, detect gray fallback.
        // Live non-blocking first: peek only, never wait on FFmpeg. A miss
        // holds last-good at the clip level and records an underrun; the
        // live worker additionally holds the full frame so a transition
        // never publishes a half-held blend. Stills use the blocking path.
        // A live hit flows into the SHARED Stage 3 upload below.
        //
        // The fetch is timed and slow fetches are logged with the worker
        // tick (Task 1): a live fetch that waited is the blocking-contract
        // violation this log exists to catch.
        let fetch_t0 = std::time::Instant::now();
        let live_tick = self.live_tick;
        let live_mode = self.live_nonblocking;
        let frame = if self.live_nonblocking {
            match provider.try_get_frame_for(provider_key, local_time_ms) {
                Some(f) => {
                    // The frame ARRIVED. It is either usable, or the provider
                    // handed back broken data — which is a genuine fault and
                    // must be reported as one. Frame validity is decided by
                    // TRANSPORT METADATA (dimensions + byte count) and by the
                    // producer's explicit synthetic flag, never by the pixel
                    // pattern: a legitimately flat frame is not a failure.
                    if let Some(problem) = ner_decoder::frame_payload_problem(&f) {
                        tracing::error!(
                            "[MEDIA_DECODE] node={} src={} frame={} local_ms={:.1} invalid frame payload: {}",
                            node_id, src, frame_idx, local_time_ms, problem,
                        );
                        self.record_fetch_failure(
                            node_id,
                            src,
                            local_time_ms,
                            GpuFetchFailureReason::InvalidFrame,
                        );
                        if let Some(cached) = self.last_good_media_for(&hold_key) {
                            return Ok(cached);
                        }
                        return Err(anyhow::anyhow!(
                            "[MEDIA_DECODE] node={} src={} frame={} invalid frame payload: {}",
                            node_id, src, frame_idx, problem,
                        ));
                    }
                    if f.synthetic {
                        tracing::error!(
                            "[MEDIA_DECODE] node={} src={} frame={} local_ms={:.1} provider returned a synthetic placeholder",
                            node_id, src, frame_idx, local_time_ms,
                        );
                        self.record_fetch_failure(
                            node_id,
                            src,
                            local_time_ms,
                            GpuFetchFailureReason::InvalidFrame,
                        );
                        if let Some(cached) = self.last_good_media_for(&hold_key) {
                            return Ok(cached);
                        }
                        return Err(anyhow::anyhow!(
                            "[MEDIA_DECODE] node={} src={} frame={} provider returned a synthetic placeholder",
                            node_id, src, frame_idx,
                        ));
                    }
                    f
                }
                None => {
                    // NOT READY — the decoder has not produced this frame yet.
                    //
                    // This is a TIMING outcome, not a decoder fault: there is
                    // no evidence that the source is broken. It is counted as
                    // a live underrun, the held frame is replayed when there
                    // is one, and NO hard decode failure is recorded — the
                    // worker's underrun gate holds the last complete frame
                    // while the playback clock keeps moving.
                    self.live_underruns += 1;
                    // WHY the frame was missing — not just THAT it was.
                    //
                    // The provider knows: how many source windows it holds,
                    // whether the pool deferred a request, whether a window
                    // was recycled, and the exact reason the last peek
                    // missed. Without it the terminal could only say
                    // "media-not-ready", and the reader had to guess whether
                    // the decoder was dead, starved, mis-positioned, or
                    // simply had no window for this source position.
                    let diagnostics = provider.stream_diagnostics();
                    let diag_summary = match &diagnostics {
                        Some(d) => format!(
                            "windows={} deferrals={} recycled={} restarts={} hits={} misses={} last_miss={}",
                            d.live_windows,
                            d.capacity_deferrals,
                            d.recycled_windows,
                            d.restarts,
                            d.try_hits,
                            d.try_misses,
                            if d.last_miss_reason.is_empty() {
                                "-"
                            } else {
                                d.last_miss_reason.as_str()
                            }
                        ),
                        None => "provider=diagnostics-unavailable".to_string(),
                    };
                    tracing::debug!(
                        target: "native_preview",
                        live_tick = live_tick,
                        node = node_id,
                        src = src,
                        provider_key = provider_key,
                        local_ms = local_time_ms,
                        frame = frame_idx,
                        fetch_us = fetch_t0.elapsed().as_micros() as u64,
                        "gpu.media-not-ready (holding last good, clock continues)",
                    );
                    if let Some(cached) = self.last_good_media_for(&hold_key) {
                        return Ok(cached);
                    }
                    // Nothing to hold and nothing to show. The placeholder is
                    // TRANSPARENT (not opaque black) so a composite that does
                    // escape the worker's underrun gate degrades to "missing
                    // layer", never to a wrong black picture.
                    tracing::warn!(
                        target: "native_preview",
                        live_tick = live_tick,
                        node = node_id,
                        src = src,
                        provider_key = provider_key,
                        frame = frame_idx,
                        local_ms = local_time_ms,
                        diag = diag_summary.as_str(),
                        "gpu.media-not-ready with no held frame; layer left empty (worker holds the last complete frame)",
                    );
                    return self.create_blank_texture(w, h);
                }
            }
        } else {
            match provider.get_frame(local_time_ms) {
            Ok(f) => {
                // Metadata validation: the shape the transport promised must
                // match the bytes it delivered. A synthetic placeholder is
                // rejected explicitly (the producer says so) — neither check
                // looks at the pixel values.
                if let Some(problem) = ner_decoder::frame_payload_problem(&f) {
                    tracing::error!(
                        "[MEDIA_DECODE] node={} src={} frame={} local_ms={:.1} invalid frame payload: {} — holding last good frame",
                        node_id, src, frame_idx, local_time_ms, problem,
                    );
                    self.record_fetch_failure(
                        node_id,
                        src,
                        local_time_ms,
                        GpuFetchFailureReason::InvalidFrame,
                    );
                    if let Some(cached) = self.last_good_media_for(&hold_key) {
                        return Ok(cached);
                    }
                    return Err(anyhow::anyhow!(
                        "[MEDIA_DECODE] node={} src={} frame={} invalid frame payload: {}",
                        node_id, src, frame_idx, problem,
                    ));
                }
                if f.synthetic {
                    tracing::error!(
                        "[MEDIA_DECODE] node={} src={} frame={} local_ms={:.1} provider returned a synthetic placeholder — holding last good frame",
                        node_id, src, frame_idx, local_time_ms,
                    );
                    self.record_fetch_failure(
                        node_id,
                        src,
                        local_time_ms,
                        GpuFetchFailureReason::InvalidFrame,
                    );
                    if let Some(cached) = self.last_good_media_for(&hold_key) {
                        return Ok(cached);
                    }
                    return Err(anyhow::anyhow!(
                        "[MEDIA_DECODE] node={} src={} frame={} provider returned a synthetic placeholder",
                        node_id, src, frame_idx,
                    ));
                }
                if frame_idx == 0 || frame_idx % 60 == 0 {
                    tracing::info!(
                        target: "native_preview",
                        live_tick = live_tick,
                        "[MEDIA_DECODE] node={} src={} frame={} decoded=true local_ms={:.1} {}x{} bytes={} live_mode={}",
                        node_id, src, frame_idx, local_time_ms, f.width, f.height, f.data.len(), live_mode,
                    );
                }
                f
            }
            Err(e) => {
                let cancelled = ner_decoder::is_preview_cancel_error(&e);
                let failure_reason = if cancelled {
                    GpuFetchFailureReason::Cancelled
                } else {
                    GpuFetchFailureReason::DecodeFailed
                };
                if let Some(cached) = self.last_good_media_for(&hold_key) {
                    if cancelled {
                        tracing::debug!(
                            target: "native_preview",
                            node = node_id,
                            frame = frame_idx,
                            "GPU media request cancelled by a newer preview generation; holding last good frame",
                        );
                    } else {
                        tracing::error!(
                            "[MEDIA_DECODE] node={} src={} frame={} local_ms={:.1} decode_failed={:?} — holding last good frame",
                            node_id, src, frame_idx, local_time_ms, e,
                        );
                    }
                    self.record_fetch_failure(
                        node_id,
                        src,
                        local_time_ms,
                        failure_reason,
                    );
                    return Ok(cached);
                }
                if cancelled {
                    tracing::debug!(
                        target: "native_preview",
                        node = node_id,
                        frame = frame_idx,
                        "GPU media request cancelled by a newer preview generation; no frame published",
                    );
                } else {
                    tracing::error!(
                        "[MEDIA_DECODE] node={} src={} frame={} local_ms={:.1} decoded=false error={:?} fallback=create_blank_texture reason=decode_failed",
                        node_id, src, frame_idx, local_time_ms, e,
                    );
                }
                self.record_fetch_failure(
                    node_id,
                    src,
                    local_time_ms,
                    failure_reason,
                );
                return self.create_blank_texture(w, h);
            }
            }
        };
        // Slow-fetch attribution (Task 1): a live fetch that waited is the
        // blocking-contract violation this log exists to catch. Thresholded
        // so healthy streams stay silent.
        //
        // The PATH matters as much as the duration: the live path must never
        // block (a live miss returns "not ready" and the worker holds its
        // last frame), while a PAUSED still legitimately decodes — a still
        // has to produce real pixels NOW. Saying which path it was turns
        // "a slow media fetch" from an accusation into a measurement.
        {
            let fetch_us = fetch_t0.elapsed().as_micros() as u64;
            if fetch_us > 50_000 {
                let path = if live_mode {
                    "LIVE (a blocking fetch here is a CONTRACT VIOLATION)"
                } else {
                    "PAUSED still (a blocking decode is expected here)"
                };
                let frame_index = provider.frame_context();
                tracing::warn!(
                    target: "native_preview",
                    live_tick = live_tick,
                    node = node_id,
                    src = src,
                    provider_key = provider_key,
                    local_ms = local_time_ms,
                    frame = frame_idx,
                    transport_frame = frame_index.unwrap_or(0),
                    fetch_us = fetch_us,
                    live_mode = live_mode,
                    path = path,
                    "[GPU] slow media fetch ({path})",
                );
            }
        }

        // Phase 1.2 diagnostic (gated by NATIVE_DIAG): name the provider
        // instance, the requested vs SERVED source timestamp, and a CPU-side
        // frame identity. `served_pts_ms - requested_ms` is the ground truth
        // for "did this clip actually get the frame it asked for, or a held
        // neighbor?" and `checksum` distinguishes a genuinely new frame from a
        // replayed one. STRICTLY observational: reads the already-resident
        // pixel buffer (no GPU readback, no extra decode, no pipeline change).
        if std::env::var("NATIVE_DIAG").is_ok() {
            let checksum = frame
                .data
                .iter()
                .step_by((frame.data.len() / 4096).max(1))
                .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
                    (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
                });
            tracing::info!(
                target: "native_preview",
                "[MEDIA_FETCH_DIAG] node={} src={} provider={:p} requested_ms={:.1} served_pts_ms={:.1} delta_ms={:.1} checksum={:#018x} len={} synthetic={} live_mode={}",
                node_id,
                src,
                Arc::as_ptr(provider) as *const (),
                local_time_ms,
                frame.pts_ms,
                frame.pts_ms - local_time_ms,
                checksum,
                frame.data.len(),
                ner_decoder::is_synthetic_fallback(&frame),
                live_mode,
            );
        }

        // Stage 3: Upload result
        if frame_idx == 0 {
            tracing::info!(
                "[MEDIA_DECODE] node={} src={} uploading_texture width={} height={} bytes={}",
                node_id,
                src,
                frame.width,
                frame.height,
                frame.data.len(),
            );
        }

        // DIAGNOSTIC: CPU-side frame data before GPU upload
        if self.debug_first_frame {
            let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                min_max_rgba(&frame.data);
            let first_pixels: Vec<String> = frame
                .data
                .chunks_exact(4)
                .take(4)
                .map(|c| format!("[{},{},{},{}]", c[0], c[1], c[2], c[3]))
                .collect();
            tracing::info!(
                "[STAGE_READBACK] frame=0 node={} kind=Media CPU_DATA w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}] pixels={:?}",
                node_id, frame.width, frame.height, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max, first_pixels,
            );
        }

        // VALIDATION: Ensure decoded frame dimensions match upload size
        let expected_bytes = (frame.width as usize)
            .saturating_mul(frame.height as usize)
            .saturating_mul(4);
        let actual_w = frame.width as u32;
        let _actual_h = frame.height as u32;
        if frame.data.len() != expected_bytes {
            let decoded_w = (frame.data.len() as u32 / 4).max(1);
            // Derive height from data length if width is known; otherwise use sqrt
            let decoded_h = if actual_w > 0 && decoded_w % actual_w == 0 {
                decoded_w / actual_w
            } else {
                (decoded_w as f64).sqrt().ceil() as u32
            };
            tracing::warn!(
                "[MEDIA_DECODE] node={} src={} DIMENSION_MISMATCH frame.data.len()={} expected={} frame.w={} frame.h={} using actual {}x{}",
                node_id, src, frame.data.len(), expected_bytes, frame.width, frame.height, decoded_w, decoded_h,
            );
            // Use actual decoded dimensions for texture creation and upload
            let (texture, _view) =
                self.create_render_target(decoded_w, decoded_h, &format!("media_{}", node_id));
            self.write_texture_aligned(
                &texture,
                &frame.data,
                decoded_w,
                decoded_h,
                &format!("media_{}", node_id),
            );
            if frame_idx == 0 {
                tracing::info!(
                    "[MEDIA_DECODE] node={} src={} texture_uploaded width={} height={} (corrected)",
                    node_id,
                    src,
                    decoded_w,
                    decoded_h,
                );
            }
            // DIAGNOSTIC: Stage readback for corrected Media upload
            if self.debug_first_frame {
                if let Ok(pixels) =
                    self.readback_texture(&texture, decoded_w.min(4), decoded_h.min(4), frame_idx)
                {
                    let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                        min_max_rgba(&pixels);
                    tracing::info!(
                        "[STAGE_READBACK] frame=0 node={} kind=Media CORRECTED w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                        node_id, decoded_w, decoded_h, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                    );
                }
            }
            let arc = Arc::new(texture);
            self.hold_last_good_media(hold_key.clone(), arc.clone());
            return Ok(arc);
        }

        // Hard validation: frame data must match declared dimensions
        let expected_bytes = (frame.width as usize)
            .saturating_mul(frame.height as usize)
            .saturating_mul(4);
        if frame.data.len() != expected_bytes {
            return Err(anyhow::anyhow!(
                "[MEDIA_DECODE] node={} src={} DATA_SIZE_MISMATCH frame.data.len()={} expected={} (w={} h={})",
                node_id, src, frame.data.len(), expected_bytes, frame.width, frame.height,
            ));
        }

        let (texture, _view) =
            self.create_render_target(frame.width, frame.height, &format!("media_{}", node_id));

        self.write_texture_aligned(
            &texture,
            &frame.data,
            frame.width,
            frame.height,
            &format!("media_{}", node_id),
        );

        if frame_idx == 0 {
            tracing::info!(
                "[MEDIA_DECODE] node={} src={} texture_uploaded width={} height={}",
                node_id,
                src,
                frame.width,
                frame.height,
            );
        }

        // DIAGNOSTIC: Stage readback for Media output
        if self.debug_first_frame {
            // Read back a small 4x4 region from the top-left corner for upload verification
            let probe_w = (frame.width / 2).max(1);
            let probe_h = (frame.height / 2).max(1);
            if let Ok(pixels) = self.readback_texture(&texture, probe_w, probe_h, frame_idx) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);

                // Compare uploaded CPU data against GPU-readback bytes for the probe region
                let probe_bytes = (probe_w as usize * probe_h as usize * 4).min(pixels.len());
                let pixel_count = (probe_w as usize * probe_h as usize).min(frame.data.len() / 4);
                let cpu_probe: &[u8] = &frame.data[..pixel_count * 4];
                let matching = cpu_probe
                    .iter()
                    .zip(pixels.iter())
                    .take(probe_bytes)
                    .filter(|(a, b)| a == b)
                    .count();
                let cpu_min_max = min_max_rgba(cpu_probe);

                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=Media OUTPUT probe={}x{} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}] \
                     CPU_R=[{},{}] CPU_G=[{},{}] CPU_B=[{},{}] CPU_A=[{},{}] \
                     gpu_cpu_match={}/{} bytes",
                    node_id, probe_w, probe_h,
                    r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                    cpu_min_max.0, cpu_min_max.1, cpu_min_max.2, cpu_min_max.3,
                    cpu_min_max.4, cpu_min_max.5, cpu_min_max.6, cpu_min_max.7,
                    matching, probe_bytes,
                );
            }
        }

        let arc = Arc::new(texture);
        self.hold_last_good_media(hold_key.clone(), arc.clone());
        Ok(arc)
    }

    /// Hold a decoded media texture as the "last good" frame for `hold_key`.
    ///
    /// The hold is what keeps the preview from going black when a live fetch
    /// fails. The map is BOUNDED: by entry count and by the GPU texture
    /// byte budget, because each entry is a full-resolution GPU texture that
    /// the old unbounded map never released.
    fn hold_last_good_media(&mut self, hold_key: String, texture: Arc<wgpu::Texture>) {
        let bytes = Self::texture_bytes(&texture);
        if let Some(old) = self.last_good_media.insert(hold_key.clone(), texture) {
            // A re-hold replaces the old texture: the old bytes leave the
            // running total.
            self.last_good_media_bytes =
                self.last_good_media_bytes.saturating_sub(Self::texture_bytes(&old));
            self.last_good_media_order.retain(|k| k != &hold_key);
        }
        self.last_good_media_bytes = self.last_good_media_bytes.saturating_add(bytes);
        self.last_good_media_order.push_back(hold_key);

        // Evict least-recently-used until BOTH bounds hold.
        while self.last_good_media.len() > GPU_LAST_GOOD_MEDIA_MAX_ENTRIES
            || self.last_good_media_bytes > GPU_MEDIA_TEXTURE_BUDGET_BYTES
        {
            let Some(oldest) = self.last_good_media_order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.last_good_media.remove(&oldest) {
                self.last_good_media_bytes =
                    self.last_good_media_bytes.saturating_sub(Self::texture_bytes(&evicted));
            }
        }
    }

    /// The GPU memory a texture holds: RGBA8, four bytes per pixel.
    fn texture_bytes(texture: &wgpu::Texture) -> usize {
        let size = texture.size();
        (size.width as usize) * (size.height as usize) * 4
    }

    /// Read the held "last good" texture for `hold_key`, marking it as the
    /// most recently used.
    fn last_good_media_for(&mut self, hold_key: &str) -> Option<Arc<wgpu::Texture>> {
        let texture = self.last_good_media.get(hold_key).cloned()?;
        // LRU bump: the most recently read hold is the one most likely to be
        // needed next, so it must not be the next eviction.
        self.last_good_media_order.retain(|k| k != hold_key);
        self.last_good_media_order.push_back(hold_key.to_string());
        Some(texture)
    }

    /// Drop every held "last good" media texture.
    ///
    /// The hold exists so a failed live fetch replays the previous frame
    /// instead of going black. That is only correct WITHIN one session and
    /// one device:
    ///
    ///   * a SESSION change (a different project) makes every held frame
    ///     foreign — replaying it would publish the previous project's
    ///     picture in the new one, which is the "silent wrong picture" the
    ///     contract forbids;
    ///   * a DEVICE change (a lost adapter, a recreated device) makes every
    ///     held texture a texture of a dead device.
    ///
    /// Today the export runtime creates a fresh `RenderPipeline` — and
    /// therefore a fresh executor — per job, so the hold never survives a
    /// session boundary by construction. This method makes that explicit
    /// rather than incidental, and gives a long-lived pipeline the hook it
    /// would need.
    pub fn invalidate_held_media(&mut self) {
        self.last_good_media.clear();
        self.last_good_media_order.clear();
        self.last_good_media_bytes = 0;
        // The readback ring holds buffers of the SAME device; drop them too
        // so a recreated device is not served the old device's buffers.
        self.readback_ring.clear();
    }

    /// How many "last good" media textures are currently held.
    pub fn held_media_count(&self) -> usize {
        self.last_good_media.len()
    }

    /// The GPU texture bytes currently held by the "last good" cache.
    pub fn held_media_bytes(&self) -> usize {
        self.last_good_media_bytes
    }

    fn create_solid_color(
        &self,
        node_id: &str,
        color: [f32; 4],
        width: f32,
        height: f32,
        border_radius_norm: f32,
    ) -> Result<Arc<wgpu::Texture>> {
        let w = width.max(1.0) as u32;
        let h = height.max(1.0) as u32;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let r = border_radius_norm.clamp(0.0, 1.0) as f64;
        if r <= 0.0 {
            for chunk in pixels.chunks_mut(4) {
                chunk[0] = (color[0] * 255.0) as u8;
                chunk[1] = (color[1] * 255.0) as u8;
                chunk[2] = (color[2] * 255.0) as u8;
                chunk[3] = (color[3] * 255.0) as u8;
            }
        } else {
            let hw = w as f64 / 2.0;
            let hh = h as f64 / 2.0;
            let half_min = hw.min(hh);
            for (i, chunk) in pixels.chunks_mut(4).enumerate() {
                let px = (i % w as usize) as f64 + 0.5;
                let py = (i / w as usize) as f64 + 0.5;
                if rounded_rect_hit(px, py, w as f64, h as f64, r * half_min) {
                    chunk[0] = (color[0] * 255.0) as u8;
                    chunk[1] = (color[1] * 255.0) as u8;
                    chunk[2] = (color[2] * 255.0) as u8;
                    chunk[3] = (color[3] * 255.0) as u8;
                }
            }
        }

        let (texture, _view) = self.create_render_target(w, h, &format!("solid_{}", node_id));

        self.write_texture_aligned(&texture, &pixels, w, h, &format!("solid_{}", node_id));

        Ok(Arc::new(texture))
    }

    /// Copy/passthrough: samples input texture into a new render target.
    fn render_copy(
        &mut self,
        node_id: &str,
        input: &Port,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "Copy '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let width = src_texture.size().width;
        let height = src_texture.size().height;
        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // DIAGNOSTIC: Bind group binding verification for Copy
        if self.debug_first_frame {
            tracing::info!(
                "[BINDGROUP_DIAG] node={} kind=Copy src_texture.size={}x{} sampler=default layout_bindings=2",
                node_id,
                src_texture.size().width,
                src_texture.size().height,
            );
        }

        let pair = self.copy_pipeline()?;
        let (target, target_view) =
            self.create_render_target(width, height, &format!("copy_out_{}", node_id));

        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("copy_bg_{}", node_id)),
                layout: &pair.1,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });

        // DIAGNOSTIC: Post-bind-group creation verification
        if self.debug_first_frame {
            tracing::info!(
                "[BINDGROUP_DIAG] node={} kind=Copy bind_group created with 2 entries (0=texture, 1=sampler) target.size={}x{}",
                node_id,
                target.size().width,
                target.size().height,
            );
        }

        self.run_fullscreen_pass(&pair.0, &target_view, &bind_group, width, height);
        Ok(Arc::new(target))
    }

    /// Text node: CPU rasterizes glyphs into a bounding-box-sized RGBA buffer,
    /// then uploads it as a GPU texture. The executor consumes canonical
    /// geometry from the render graph (`bounds`) â€” it never computes layout.
    ///
    /// The render graph is identical to other nodes; only the texture source
    /// differs (CPU rasterization vs GPU shader).
    #[allow(clippy::too_many_arguments)]
    fn render_text_node(
        &mut self,
        node_id: &str,
        typography: &ner_evaluation::types::EvaluatedTypography,
        _position_x: f64,
        _position_y: f64,
        opacity: f64,
        bounds: (f64, f64, f64, f64),
        graph: &RenderGraph,
        frame_idx: u64,
    ) -> Result<Arc<wgpu::Texture>> {
        // SSAA is a RENDERER-QUALITY concern (Round 5): the render graph only
        // describes final scene geometry (`bounds`); the executor internally
        // supersamples. `raster_scale` never leaves this function.
        let raster_scale = self.text_supersample;
        let (bx0, by0, bx1, by1) = bounds;
        let bbox_w = ((bx1 - bx0).max(1.0)) as u32;
        let bbox_h = ((by1 - by0).max(1.0)) as u32;
        // Internal SSAA: raster at `raster_scale`Ã— then downsample back to the
        // base rect. The graph's `bounds` stays base â€” only the executor's
        // temporary texture is larger.
        let tex_w = (bbox_w as f64 * raster_scale).ceil().max(1.0) as u32;
        let tex_h = (bbox_h as f64 * raster_scale).ceil().max(1.0) as u32;

        // OBSERVATIONAL ONLY: dump the EvaluatedTypography this executor
        // received from the render graph (the single IR-derived object â€” no
        // re-synthesis). Never changes rendering.
        if diag_enabled() {
            ner_evaluation::diag::log_stage_rows(
                "Executor",
                node_id,
                &ner_evaluation::diag::text_node_rows_full(typography),
            );
        }

        // 1. CPU rasterize into the (possibly supersampled) bounding-box buffer.
        let mut rgba = vec![0u8; (tex_w * tex_h * 4) as usize];

        // The executor consumes the exact IR-derived `EvaluatedTypography`
        // produced by evaluation â€” no reconstruction (Phase D2/D3). Word
        // positions are offset to bounding-box-local coordinates so the text
        // renderer draws into the small buffer.
        let mut typography = typography.clone();
        for w in &mut typography.words {
            // (WS-3/Round 5) Supersample: place words into the rsÃ— raster buffer
            // by offsetting to the base bbox origin then scaling the whole layout
            // (position + size + font) to the higher-res texture. The box model
            // (caption group box + any per-word box) is scaled by the same factor
            // so the red box hugs the text identically after downsample â€” without
            // this the box padding/border came out 2Ã— too tight vs Preview. The
            // GPU then downsamples this texture back to the final base rect.
            w.x = (w.x - bx0) * raster_scale;
            w.y = (w.y - by0) * raster_scale;
            w.width *= raster_scale;
            w.height *= raster_scale;
            w.font_size *= raster_scale;
            w.offset_x *= raster_scale;
            w.offset_y *= raster_scale;
            if raster_scale != 1.0 {
                if let Some(b) = w.word_box.as_mut() {
                    scale_box_geometry(b, raster_scale);
                }
            }
        }
        if raster_scale != 1.0 {
            if let Some(gb) = typography.caption_group_box.as_mut() {
                scale_box_geometry(gb, raster_scale);
            }
        }

        ner_evaluation::text_renderer::render_text(
            &mut rgba,
            bbox_w,
            bbox_h,
            &typography,
            opacity,
            &self.font_store,
            frame_idx,
            frame_idx == 0,
            node_id,
        );

        // Forensic: capture the CPU-rasterized text buffer (before upload) and
        // the identical buffer handed to wgpu (upload). Pair `cpu_rasterâ†”gpu_upload`.
        if let Some(f) = ner_forensic::forensic() {
            if f.should_capture(frame_idx) {
                f.record_rgba(
                    "cpu_raster",
                    ner_forensic::StageKind::CpuRaster,
                    frame_idx,
                    node_id,
                    &rgba,
                    tex_w,
                    tex_h,
                    None,
                );
                f.record_rgba(
                    "gpu_upload",
                    ner_forensic::StageKind::GpuUpload,
                    frame_idx,
                    node_id,
                    &rgba,
                    tex_w,
                    tex_h,
                    None,
                );
            }
        }

        // 2. Upload small texture. `bytes_per_row` is padded to the WebGPU
        //    256-byte alignment â€” an unaligned `bbox_w * 4` fails validation and
        //    the upload is silently dropped (visible as zebra-pattern/empty text).
        if diag_enabled() && should_log_frame(frame_idx) {
            // (Round 5) Texture-size / memory diagnostic for the internal SSAA
            // raster. The render graph only ever sees `bbox_wÃ—bbox_h` (base); this
            // is the executor's temporary supersampled texture. Surface it so
            // memory/throughput regressions are observable and separable from
            // scene geometry.
            tracing::info!(
                "[TEXT_RASTER] node={} raster_scale={:.2} base={}x{} raster={}x{} bytes={} (base would be {})",
                node_id, raster_scale, bbox_w, bbox_h, tex_w, tex_h,
                tex_w as usize * tex_h as usize * 4,
                bbox_w as usize * bbox_h as usize * 4,
            );
            Self::dump_png_diag(
                &format!("text_{}_f{}", node_id, frame_idx),
                &rgba,
                tex_w,
                tex_h,
            );
        }
        let texture = Arc::new(
            self.create_render_target(tex_w, tex_h, &format!("text_{}", node_id))
                .0,
        );
        self.write_texture_aligned(&texture, &rgba, tex_w, tex_h, &format!("text_{}", node_id));

        // 2b. GPU readback verification (diag only): confirm the uploaded bytes
        // survived the aligned write by reading back the FULL raster texture and
        // comparing row-by-row against the CPU buffer, respecting each buffer's
        // row stride (CPU rows are `tex_w * 4`, GPU readback rows are
        // `probe_w * 4`). A flat zip would compare wrong columns from row 1 on,
        // silently "verifying" a misaligned upload. Any mismatch indicates a
        // layout/alignment defect.
        if diag_enabled() && should_log_frame(frame_idx) {
            let probe_w = tex_w.max(1);
            let probe_h = tex_h.max(1);
            if let Ok(pixels) = self.readback_texture(&texture, probe_w, probe_h, frame_idx) {
                let gpu_row = probe_w as usize * 4;
                let cpu_row = tex_w as usize * 4;
                let total = (probe_w * probe_h * 4) as usize;
                let mut matching = 0usize;
                for row in 0..probe_h as usize {
                    let gpu_off = row * gpu_row;
                    let cpu_off = row * cpu_row;
                    for col in 0..gpu_row {
                        if pixels.get(gpu_off + col) == rgba.get(cpu_off + col) {
                            matching += 1;
                        }
                    }
                }
                let (g_r_min, g_r_max, g_g_min, g_g_max, g_b_min, g_b_max, g_a_min, g_a_max) =
                    min_max_rgba(&pixels);
                let (c_r_min, c_r_max, c_g_min, c_g_max, c_b_min, c_b_max, c_a_min, c_a_max) =
                    min_max_rgba(&rgba);
                tracing::info!(
                    "[STAGE_READBACK] frame={} node={} kind=Text OUTPUT probe={}x{} \
                     GPU_R=[{},{}] GPU_G=[{},{}] GPU_B=[{},{}] GPU_A=[{},{}] \
                     CPU_R=[{},{}] CPU_G=[{},{}] CPU_B=[{},{}] CPU_A=[{},{}] \
                     gpu_cpu_match={}/{} aligned_upload=true stride_correct=true",
                    frame_idx,
                    node_id,
                    probe_w,
                    probe_h,
                    g_r_min,
                    g_r_max,
                    g_g_min,
                    g_g_max,
                    g_b_min,
                    g_b_max,
                    g_a_min,
                    g_a_max,
                    c_r_min,
                    c_r_max,
                    c_g_min,
                    c_g_max,
                    c_b_min,
                    c_b_max,
                    c_a_min,
                    c_a_max,
                    matching,
                    total,
                );
            }
        }

        // 3. Log upload size for bandwidth tracking.
        if frame_idx == 0 || frame_idx % 15 == 0 {
            let full_canvas_bytes = graph.frame_width * graph.frame_height * 4;
            let saved_pct = if full_canvas_bytes > 0 {
                (1.0 - rgba.len() as f64 / full_canvas_bytes as f64) * 100.0
            } else {
                0.0
            };
            tracing::info!(
                "[TEXT_UPLOAD] frame={} node={} raster={}x{} bytes={} (base {}x{}, vs full canvas {} bytes, saved {:.1}%)",
                frame_idx, node_id, tex_w, tex_h, rgba.len(),
                bbox_w, bbox_h, full_canvas_bytes, saved_pct,
            );
        }

        // 4. (Round 5) Internal SSAA downsample: the executor rasterized at
        // `raster_scale`Ã— into `texture`; downscale it back to the base rect so
        // the downstream Transform node (and every other consumer) only ever sees
        // the final `bbox_wÃ—bbox_h` output. The graph geometry is untouched.
        let out_texture = if raster_scale != 1.0 {
            self.downscale_text_raster(node_id, texture, tex_w, tex_h, raster_scale, frame_idx)?
        } else {
            texture
        };
        Ok(out_texture)
    }

    /// Internal SSAA downsample (Round 5): the text was rasterized into an
    /// `rsÃ—` temporary texture; collapse it back to the base rect so the rest of
    /// the graph only ever sees final geometry. Implemented by reusing the
    /// Transform pass with `scale = 1/rs` â€” the graph's Transform node stays
    /// 1x-identical (it sees the already-downscaled base texture).
    fn downscale_text_raster(
        &mut self,
        node_id: &str,
        src: Arc<wgpu::Texture>,
        src_w: u32,
        src_h: u32,
        rs: f64,
        frame_idx: u64,
    ) -> Result<Arc<wgpu::Texture>> {
        let out_w = (src_w as f64 / rs).round().max(1.0) as u32;
        let out_h = (src_h as f64 / rs).round().max(1.0) as u32;
        let mut map: std::collections::HashMap<String, Arc<wgpu::Texture>> =
            std::collections::HashMap::new();
        map.insert(node_id.to_string(), src);
        self.render_transform(
            node_id,
            &Port::new(node_id),
            (out_w as f64) * 0.5,
            (out_h as f64) * 0.5,
            1.0 / rs,
            1.0 / rs,
            0.0,
            0.5,
            0.5,
            false,
            false,
            src_w as f32,
            src_h as f32,
            &map,
            frame_idx,
        )
    }

    /// Transform: spatial transform (position, scale, rotation, anchor, flip).
    fn render_transform(
        &mut self,
        node_id: &str,
        input: &Port,
        x: f64,
        y: f64,
        scale_x: f64,
        scale_y: f64,
        rotate: f64,
        anchor_x: f64,
        anchor_y: f64,
        flip_x: bool,
        flip_y: bool,
        source_width: f32,
        source_height: f32,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_idx: u64,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "Transform '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create pipeline on first use
        if self.transform_pipeline.is_none() {
            let layout =
                self.device
                    .device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("transform_layout"),
                        entries: &[
                            wgpu::BindGroupLayoutEntry {
                                binding: 0,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
                                    view_dimension: wgpu::TextureViewDimension::D2,
                                    multisampled: false,
                                },
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 1,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 2,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Buffer {
                                    ty: wgpu::BufferBindingType::Uniform,
                                    has_dynamic_offset: false,
                                    min_binding_size: None,
                                },
                                count: None,
                            },
                        ],
                    });
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "fullscreen_quad",
                shaders::FULLSCREEN_QUAD_VERT,
            );
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "transform_frag",
                shaders::TRANSFORM_FRAGMENT,
            );
            let vert = self.shader("fullscreen_quad")?;
            let frag = self.shader("transform_frag")?;
            let pipe = self.build_fullscreen_pipeline(
                "transform_pipeline",
                vert,
                frag,
                "fs_transform",
                &layout,
            );
            self.transform_pipeline = Some(Arc::new((pipe, layout)));
        }

        let arc = self
            .transform_pipeline
            .as_ref()
            .context("Transform pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;

        // Rotation over-extent: the output must be the rotated AABB of the
        // scaled source, not merely `source Ã— |scale|`. Without this expansion
        // the rotated styled text (box + border + shadow) is clipped to a
        // `source Ã— scale` rectangle â€” the "border doesn't match / layout
        // compressed" symptom. Mirrors `composite_rotated` + the render-graph
        // builder, which size the node the same way.
        let box_w = (source_width as f64 * scale_x.abs()).max(1.0);
        let box_h = (source_height as f64 * scale_y.abs()).max(1.0);
        let (out_w, out_h) = if rotate != 0.0 {
            let r = rotate.to_radians();
            let c = r.cos().abs();
            let s = r.sin().abs();
            let ex = box_w * 0.5;
            let ey = box_h * 0.5;
            (
                ((ex * c + ey * s) * 2.0).max(1.0) as u32,
                ((ex * s + ey * c) * 2.0).max(1.0) as u32,
            )
        } else {
            (box_w as u32, box_h as u32)
        };

        let (target, target_view) =
            self.create_render_target(out_w, out_h, &format!("transform_out_{}", node_id));

        // Build the transform uniform via the shared typed struct. Its
        // #[repr(C)] layout matches the WGSL `TransformParams` struct
        // field-for-field; field offsets are asserted in shaders.rs tests.
        // `x`/`y` here is the builder-resolved box-local pivot
        // (`anchor * box_size`) â€” consumed verbatim as the transform's pivot,
        // never re-derived from the anchor (TRANSFORM_CONTRACT.md Â§2.1/Â§6).
        let params = shaders::TransformParams::new(
            out_w as f32,
            out_h as f32,
            [x as f32, y as f32],
            [scale_x as f32, scale_y as f32],
            [anchor_x as f32, anchor_y as f32],
            rotate.to_radians() as f32,
            source_width,
            source_height,
            flip_x,
            flip_y,
        );
        let param_data = bytemuck::bytes_of(&params);

        let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("transform_ubo_{}", node_id)),
            size: std::mem::size_of::<shaders::TransformParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.device.queue.write_buffer(&uniform_buf, 0, param_data);

        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("transform_bg_{}", node_id)),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform_buf.as_entire_binding(),
                    },
                ],
            });

        // DIAGNOSTIC: Pre-draw bind group and texture binding verification
        if self.debug_first_frame {
            tracing::info!(
                "[TRANSFORM_DIAG] node={} src_texture.size={}x{} src_texture.format={:?} target.size={}x{} target.format={:?} sample_count=1 mip_level=1",
                node_id,
                src_texture.size().width,
                src_texture.size().height,
                src_texture.format(),
                target.size().width,
                target.size().height,
                target.format(),
            );
            tracing::info!(
                "[TRANSFORM_DIAG] node={} bind_group_layout_entries=3 (0=texture, 1=sampler, 2=uniform) bind_group_entries=3",
                node_id,
            );
            tracing::info!(
                "[TRANSFORM_DIAG] node={} sampler=FilteringClampToEdge uniform_buf_size={} bytes_per_row={}",
                node_id,
                std::mem::size_of::<shaders::TransformParams>(),
                out_w * 4,
            );
            tracing::info!(
                "[TRANSFORM_DIAG] node={} uniform_params={:?}",
                node_id,
                params,
            );
        }

        // Run the transform pass. Its output is the final result for this node.
        self.run_fullscreen_pass(pipeline, &target_view, &bind_group, out_w, out_h);

        // DIAGNOSTIC: Stage readback for Transform (INPUT + OUTPUT)
        if self.debug_first_frame {
            let (sw, sh) = (src_texture.size().width, src_texture.size().height);
            if let Ok(pixels) = self.readback_texture(src_texture, 4, 4, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=Transform INPUT w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, sw, sh, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
            if let Ok(pixels) = self.readback_texture(&target, out_w, out_h, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=Transform OUTPUT(full) w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, out_w, out_h, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }

            // DIAGNOSTIC (per user request): CPU mirror of `fs_transform`'s
            // inverse mapping. A 4x4 top-left readback is misleading for a
            // transform whose top-left output pixel maps to the source's
            // transparent rounded corner â€” it reads zero even when the rest of
            // the output is valid. This reports the ACTUAL source UV each output
            // pixel samples and how many lie inside [0,1].
            let total = (out_w as u64).saturating_mul(out_h as u64);
            let mut inside = 0u64;
            for py in 0..out_h {
                for px in 0..out_w {
                    let frag_x = px as f64 + 0.5;
                    let frag_y = py as f64 + 0.5;
                    let rel_x = frag_x - x;
                    let rel_y = frag_y - y;
                    let src_x = rel_x / scale_x.max(1e-4) + anchor_x * source_width as f64;
                    let src_y = rel_y / scale_y.max(1e-4) + anchor_y * source_height as f64;
                    let u = src_x / source_width as f64;
                    let v = src_y / source_height as f64;
                    if u >= 0.0 && u <= 1.0 && v >= 0.0 && v <= 1.0 {
                        inside += 1;
                    }
                }
            }
            let uv_at = |px: f64, py: f64| -> (f64, f64) {
                let frag_x = px + 0.5;
                let frag_y = py + 0.5;
                let rel_x = frag_x - x;
                let rel_y = frag_y - y;
                let src_x = rel_x / scale_x.max(1e-4) + anchor_x * source_width as f64;
                let src_y = rel_y / scale_y.max(1e-4) + anchor_y * source_height as f64;
                (src_x / source_width as f64, src_y / source_height as f64)
            };
            let center = uv_at((out_w as f64 - 1.0) / 2.0, (out_h as f64 - 1.0) / 2.0);
            let tl = uv_at(0.0, 0.0);
            let br = uv_at((out_w - 1) as f64, (out_h - 1) as f64);
            let pct = if total > 0 {
                (inside as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            tracing::info!(
                "[TRANSFORM_UV] node={} out={}x{} src={}x{} pivot=({:.3},{:.3}) scale=({:.3},{:.3}) anchor=({:.3},{:.3}) center_uv=({:.3},{:.3}) tl_uv=({:.3},{:.3}) br_uv=({:.3},{:.3}) uv_inside_pct={:.2}% any_fragment_samples_source={}",
                node_id, out_w, out_h, source_width as u32, source_height as u32,
                x, y, scale_x, scale_y, anchor_x, anchor_y,
                center.0, center.1, tl.0, tl.1, br.0, br.1, pct, inside > 0,
            );
        }

        // EXPERIMENT: GPU test texture â€” 2x2 checkerboard through Copy â†’ Output
        // If Media upload is broken but the render pipeline is healthy,
        // this will produce visible (non-black) output.
        // If both Media and test texture produce black, the pipeline itself is broken.
        if self.debug_first_frame {
            let test_tex = self.create_test_texture(&format!("test_texture_{}", node_id));
            let test_src_view = test_tex.create_view(&wgpu::TextureViewDescriptor::default());

            let pair = self.copy_pipeline()?;
            let (test_target, test_target_view) =
                self.create_render_target(2, 2, &format!("test_copy_out_{}", node_id));

            let test_bind_group =
                self.device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("test_copy_bg_{}", node_id)),
                        layout: &pair.1,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&test_src_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                        ],
                    });

            self.run_fullscreen_pass(&pair.0, &test_target_view, &test_bind_group, 2, 2);

            // Read back the test texture output
            if let Ok(pixels) = self.readback_texture(&test_target, 2, 2, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[TEST_TEXTURE] frame=0 node={} test_copy OUTPUT w=2 h=2 R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }

            // Also read back the raw test texture to verify upload worked
            if let Ok(pixels) = self.readback_texture(&test_tex, 2, 2, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[TEST_TEXTURE] frame=0 node={} test_texture RAW w=2 h=2 R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }

            // EXPERIMENT 2: GPU checkerboard through Transform (identity)
            // This isolates the Transform stage itself â€” if the checkerboard
            // comes through Transform with identity params and produces video,
            // the transform math is correct and the Media handoff is the bug.
            // If it's still black, the Transform pipeline (bindings, shader,
            // render pass) is broken regardless of the source texture.
            {
                let test_tex2 =
                    self.create_test_texture(&format!("test_transform_tex_{}", node_id));
                let test_src_view2 = test_tex2.create_view(&wgpu::TextureViewDescriptor::default());

                // Get or create the transform pipeline
                if self.transform_pipeline.is_none() {
                    let layout = self.device.device.create_bind_group_layout(
                        &wgpu::BindGroupLayoutDescriptor {
                            label: Some("test_transform_layout"),
                            entries: &[
                                wgpu::BindGroupLayoutEntry {
                                    binding: 0,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Texture {
                                        sample_type: wgpu::TextureSampleType::Float {
                                            filterable: true,
                                        },
                                        view_dimension: wgpu::TextureViewDimension::D2,
                                        multisampled: false,
                                    },
                                    count: None,
                                },
                                wgpu::BindGroupLayoutEntry {
                                    binding: 1,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Sampler(
                                        wgpu::SamplerBindingType::Filtering,
                                    ),
                                    count: None,
                                },
                                wgpu::BindGroupLayoutEntry {
                                    binding: 2,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Buffer {
                                        ty: wgpu::BufferBindingType::Uniform,
                                        has_dynamic_offset: false,
                                        min_binding_size: None,
                                    },
                                    count: None,
                                },
                                wgpu::BindGroupLayoutEntry {
                                    binding: 3,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Buffer {
                                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                                        has_dynamic_offset: false,
                                        min_binding_size: None,
                                    },
                                    count: None,
                                },
                            ],
                        },
                    );
                    let _ = self.shaders.get_or_compile(
                        &self.device.device,
                        "fullscreen_quad",
                        shaders::FULLSCREEN_QUAD_VERT,
                    );
                    let _ = self.shaders.get_or_compile(
                        &self.device.device,
                        "transform_frag",
                        shaders::TRANSFORM_FRAGMENT,
                    );
                    let vert = self.shader("fullscreen_quad")?;
                    let frag = self.shader("transform_frag")?;
                    let pipe = self.build_fullscreen_pipeline(
                        "test_transform_pipeline",
                        vert,
                        frag,
                        "fs_transform",
                        &layout,
                    );
                    self.transform_pipeline = Some(Arc::new((pipe, layout)));
                }
                let arc = self
                    .transform_pipeline
                    .as_ref()
                    .context("Test transform pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;

                // Identity uniform: scale=1, position=0, no rotation, no flip
                // Source size matches the 2x2 test texture.
                let identity_params = shaders::TransformParams::new(
                    2.0,
                    2.0,
                    [0.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 0.0],
                    0.0,
                    2.0,
                    2.0,
                    false,
                    false,
                );
                let identity_ubo = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("test_transform_identity_ubo_{}", node_id)),
                    size: std::mem::size_of::<shaders::TransformParams>() as u64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device.queue.write_buffer(
                    &identity_ubo,
                    0,
                    bytemuck::bytes_of(&identity_params),
                );

                let test_transform_bg =
                    self.device
                        .device
                        .create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some(&format!("test_transform_bg_{}", node_id)),
                            layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: wgpu::BindingResource::TextureView(&test_src_view2),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 2,
                                    resource: identity_ubo.as_entire_binding(),
                                },
                            ],
                        });

                let (test_t_target, test_t_target_view) =
                    self.create_render_target(2, 2, &format!("test_transform_out_{}", node_id));
                self.run_fullscreen_pass(pipeline, &test_t_target_view, &test_transform_bg, 2, 2);

                if let Ok(pixels) = self.readback_texture(&test_t_target, 2, 2, 0) {
                    let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                        min_max_rgba(&pixels);
                    tracing::info!(
                        "[TEST_TEXTURE] frame=0 node={} test_transform OUTPUT w=2 h=2 R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                        node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                    );
                }
            }
        }

        // Forensic bisection (WS-1): dump the transformed text texture so the
        // pre-upload raster (`text_<id>_f0.png`) can be diffed against the
        // post-transform result (Rotation/Scale resample lives in this pass).
        if diag_enabled() && should_log_frame(frame_idx) {
            if let Ok(pixels) = self.readback_texture(&target, out_w, out_h, frame_idx) {
                Self::dump_png_diag(
                    &format!("text_{}_f{}_transform", node_id, frame_idx),
                    &pixels,
                    out_w,
                    out_h,
                );
            }
        }

        Ok(Arc::new(target))
    }

    /// Create a tiny 2x2 checkerboard texture on the GPU for pipeline diagnostics.
    /// Red, Green, Blue, White â€” no CPU upload involved.
    fn create_test_texture(&self, label: &str) -> wgpu::Texture {
        let pixel_data: [u8; 16] = [
            255, 0, 0, 255, // Red
            0, 255, 0, 255, // Green
            0, 0, 255, 255, // Blue
            255, 255, 255, 255, // White
        ];
        let texture = self.device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        self.device.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixel_data,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(8),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
        );
        texture
    }

    /// Crop: crops the input texture to the given fractional rect.
    fn render_crop(
        &mut self,
        node_id: &str,
        input: &Port,
        top: f64,
        right: f64,
        bottom: f64,
        left: f64,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "Crop '{}' input '{}' not found",
            node_id, input.node_id
        ))?;

        if top <= 0.0 && right <= 0.0 && bottom <= 0.0 && left <= 0.0 {
            return Ok(Arc::clone(src_texture));
        }

        if self.crop_pipeline.is_none() {
            let layout =
                self.device
                    .device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("crop_layout"),
                        entries: &[
                            wgpu::BindGroupLayoutEntry {
                                binding: 0,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
                                    view_dimension: wgpu::TextureViewDimension::D2,
                                    multisampled: false,
                                },
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 1,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 2,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Buffer {
                                    ty: wgpu::BufferBindingType::Uniform,
                                    has_dynamic_offset: false,
                                    min_binding_size: None,
                                },
                                count: None,
                            },
                        ],
                    });
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "fullscreen_quad",
                shaders::FULLSCREEN_QUAD_VERT,
            );
            let crop_frag = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct CropParams { uv_min: vec2<f32>, uv_max: vec2<f32>, };
@group(0) @binding(2) var<uniform> params: CropParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_crop(input: VertexOutput) -> @location(0) vec4<f32> {
    let src_uv = params.uv_min + input.uv * (params.uv_max - params.uv_min);
    return textureSample(input_texture, input_sampler, src_uv);
}
";
            let _ = self
                .shaders
                .get_or_compile(&self.device.device, "crop_frag", crop_frag);
            let vert = self.shader("fullscreen_quad")?;
            let frag = self.shader("crop_frag")?;
            let pipe =
                self.build_fullscreen_pipeline("crop_pipeline", vert, frag, "fs_crop", &layout);
            self.crop_pipeline = Some(Arc::new((pipe, layout)));
        }

        let arc = self
            .crop_pipeline
            .as_ref()
            .context("Crop pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;
        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let src_size = src_texture.size();
        let src_w = src_size.width as f64;
        let src_h = src_size.height as f64;
        let uv_min_x = (left / src_w).clamp(0.0, 1.0) as f32;
        let uv_min_y = (top / src_h).clamp(0.0, 1.0) as f32;
        let uv_max_x = (1.0 - right / src_w).clamp(0.0, 1.0) as f32;
        let uv_max_y = (1.0 - bottom / src_h).clamp(0.0, 1.0) as f32;
        let out_w = ((uv_max_x - uv_min_x) as f64 * src_w).max(1.0) as u32;
        let out_h = ((uv_max_y - uv_min_y) as f64 * src_h).max(1.0) as u32;

        let (target, target_view) =
            self.create_render_target(out_w, out_h, &format!("crop_out_{}", node_id));

        let params: [f32; 4] = [uv_min_x, uv_min_y, uv_max_x, uv_max_y];
        let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("crop_ubo_{}", node_id)),
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.device
            .queue
            .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&params[..]));

        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("crop_bg_{}", node_id)),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform_buf.as_entire_binding(),
                    },
                ],
            });

        self.run_fullscreen_pass(pipeline, &target_view, &bind_group, out_w, out_h);
        Ok(Arc::new(target))
    }

    /// Effect stack: runs each effect as a separate fullscreen pass.
    fn render_effect_stack(
        &mut self,
        node_id: &str,
        input: &Port,
        effects: &[EffectOp],
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "EffectStack '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_w = src_texture.size().width;
        let src_h = src_texture.size().height;

        if effects.is_empty() {
            return Ok(Arc::clone(src_texture));
        }

        // Copy input to a mutable target for the effect chain
        let (t0, v0) =
            self.create_render_target(src_w, src_h, &format!("effect_input_{}", node_id));
        let mut current_tex: Arc<wgpu::Texture> = Arc::new(t0);
        let mut current_view = v0;
        // Copy source into the first target using a copy pass
        {
            let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let pair = self.copy_pipeline()?;
            let bg = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("effect_copy_bg_{}", node_id)),
                    layout: &pair.1,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                });
            self.run_fullscreen_pass(&pair.0, &current_view, &bg, src_w, src_h);
        }

        for (i, effect) in effects.iter().enumerate() {
            tracing::info!("[FX_STACK] node={} i={} kind={} muted={} params_grayscale={:?} params_brightness={:?}", node_id, i, effect.kind, effect.params.muted, effect.params.grayscale, effect.params.brightness);
            if effect.params.muted {
                continue;
            }

            let pair = self.effect_pipeline(effect)?;
            let (ref pipeline, ref layout) = *pair;

            let (nt, nv) =
                self.create_render_target(src_w, src_h, &format!("effect_{}_{}", node_id, i));
            let next_tex: Arc<wgpu::Texture> = Arc::new(nt);
            let next_view = nv;

            let params_vec = self.build_effect_params(effect);
            let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("effect_ubo_{}_{}", node_id, i)),
                size: params_vec.len() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.device.queue.write_buffer(&uniform_buf, 0, &params_vec);

            let input_view = current_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("effect_bg_{}_{}", node_id, i)),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&input_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniform_buf.as_entire_binding(),
                        },
                    ],
                });

            self.run_fullscreen_pass(pipeline, &next_view, &bind_group, src_w, src_h);

            // Effect masking (canonical mask system): mask = spatial selector
            // for the effect. Composite the masked effect contribution over
            // the un-masked input:
            //   output = input * (1 - cov) + effect(input) * cov
            // The masked texture comes back premultiplied by its coverage
            // (fs_mask), so a premultiplied source-over blend does the mix.
            let masked_composite = if !effect.masks.is_empty() {
                let mut prev = HashMap::new();
                prev.insert("__fx_masked_input".to_string(), Arc::clone(&next_tex));
                let effected_masked = self.render_mask(
                    &format!("{}_{}", node_id, i),
                    &Port::new("__fx_masked_input"),
                    &effect.masks,
                    &prev,
                    src_w,
                    src_h,
                )?;
                Some(self.over_blend_composite(
                    node_id,
                    i,
                    &current_tex,
                    &effected_masked,
                    src_w,
                    src_h,
                )?)
            } else {
                None
            };

            // Stage 12: Effect chain step logging (diag)
            if diag_enabled() {
                tracing::info!(
                    "[GPU] Effect Chain: node={} [{}] {}\n  {}x{} â†’ {}x{}",
                    node_id,
                    i,
                    effect.kind,
                    src_w,
                    src_h,
                    src_w,
                    src_h,
                );
            }

            drop(current_view);
            match masked_composite {
                Some(composited) => {
                    let view = composited.create_view(&wgpu::TextureViewDescriptor::default());
                    current_tex = Arc::new(composited);
                    current_view = view;
                }
                None => {
                    current_tex = next_tex;
                    current_view = next_view;
                }
            }
        }

        // DIAGNOSTIC: Stage readback for EffectStack (INPUT + OUTPUT)
        if self.debug_first_frame {
            let (sw, sh) = (src_texture.size().width, src_texture.size().height);
            if let Ok(pixels) = self.readback_texture(src_texture, 4, 4, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=EffectStack INPUT w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, sw, sh, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
            if let Ok(pixels) = self.readback_texture(&current_tex, 4, 4, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=EffectStack OUTPUT w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, sw, sh, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
        }

        Ok(current_tex)
    }

    /// Transition: two-input blend using the appropriate shader for the transition kind.
    fn render_transition(
        &mut self,
        node_id: &str,
        input_a: &Port,
        input_b: &Port,
        progress: f64,
        kind: &str,
        params: &HashMap<String, f64>,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let tex_a = previous.get(&input_a.node_id).context(format!(
            "Transition '{}' input_a '{}' not found",
            node_id, input_a.node_id
        ))?;
        let tex_b = previous.get(&input_b.node_id).context(format!(
            "Transition '{}' input_b '{}' not found",
            node_id, input_b.node_id
        ))?;

        let view_a = tex_a.create_view(&wgpu::TextureViewDescriptor::default());
        let view_b = tex_b.create_view(&wgpu::TextureViewDescriptor::default());

        let w = tex_a.size().width.max(tex_b.size().width);
        let h = tex_a.size().height.max(tex_b.size().height);

        let (target, target_view) =
            self.create_render_target(w, h, &format!("transition_out_{}", node_id));

        // An unknown transition kind is an EXPLICIT outcome, never a
        // cross-dissolve.
        //
        // The retired code degraded to `FALLBACK_TRANSITION_KIND` with a loud
        // log. That published a DIFFERENT transition than the user chose, and
        // it looked like it worked — the "silent wrong fallback" the contract
        // forbids. The render graph builder now rejects an unknown kind
        // before it reaches here; this is the second line of defence for a
        // kind that slips through (a corrupted or empty kind), and it fails
        // the frame so the caller holds its last complete frame.
        let kind = match ner_evaluation::types::resolve_transition_kind(kind) {
            Some(k) => k,
            None => {
                anyhow::bail!(
                    "[RENDERER_TRANSITION] unsupported transition kind '{kind}' on node '{node_id}' — \
                     the frame is not rendered (the caller holds its last complete frame)"
                );
            }
        };

        match kind {
            _ if CORE_WIPE_KINDS.contains(&kind) => {
                let (
                    mut variant,
                    mut softness,
                    mut direction,
                    mut angle,
                    mut bands,
                    mut blocks,
                    mut orientation,
                    mut blades,
                    mut feather,
                ) = mask_wipe_variant(kind);
                if let Some(v) = params.get("softness") {
                    softness = *v as f32;
                }
                if let Some(v) = params.get("direction") {
                    direction = *v as f32;
                }
                if let Some(v) = params.get("angle") {
                    angle = *v as f32;
                }
                if let Some(v) = params.get("startAngle") {
                    angle = *v as f32;
                }
                if let Some(v) = params.get("bands") {
                    bands = *v as f32;
                }
                if let Some(v) = params.get("u_blocks") {
                    blocks = *v as f32;
                }
                if let Some(v) = params.get("blocks") {
                    blocks = *v as f32;
                }
                if let Some(v) = params.get("orientation") {
                    orientation = *v as f32;
                }
                if let Some(v) = params.get("splitDir") {
                    orientation = *v as f32;
                }
                // The panel's control is `splitDirection` (a SELECT, encoded
                // as the option index); `splitDir` is the retired spelling.
                if let Some(v) = params.get("splitDirection") {
                    orientation = *v as f32;
                }
                if let Some(v) = params.get("blades") {
                    blades = *v as f32;
                }
                if let Some(v) = params.get("feather") {
                    feather = *v as f32;
                }
                if self.mask_wipe_pipeline.is_none() {
                    self.create_mask_wipe_pipeline()?;
                }
                let arc = self
                    .mask_wipe_pipeline
                    .as_ref()
                    .context("Mask wipe pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    variant as f32,
                    softness as f32,
                    direction as f32,
                    angle as f32,
                    bands as f32,
                    blocks as f32,
                    orientation as f32,
                    blades as f32,
                    (w as f32 / h as f32),
                    feather as f32,
                    w as f32,
                    h as f32,
                    0.0,
                    0.0,
                    0.0,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("mask_wipe_ubo_{}", node_id)),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("mask_wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "slide"
            | "whip"
            | "cross-zoom"
            | "fi-block-motion"
            | "fi-pop-motion"
            | "fi-pull-motion"
            | "fi-spring-motion"
            | "fi-stretch-impact"
            | "fi-motion-camera"
            | "fi-motion-tween"
            | "fi-film-roll"
            | "fi-mirror-impact"
            | "fi-slice"
            | "fi-split-impact"
            | "fi-stretch-wipe"
            | "fi-panel-wipe"
            | "fi-plateau-wipe"
            | "fi-shape-flow"
            | "fi-wave-impact"
            | "vr-gradient-wipe"
            | "vr-iris-wipe"
            | "fi-burn-chroma"
            | "fi-star-wipe-impact"
            | "fi-typewriter-impact"
            | "fi-chaos" => {
                if self.transform_pipelines.get(kind).is_none() {
                    self.get_or_create_transform_pipeline(kind)?;
                }
                let arc = self
                    .transform_pipelines
                    .get(kind)
                    .context("Transform pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let (p1, p2, p3) = match kind {
                    "slide" => (params.get("direction").copied().unwrap_or(1.0), 0.0, 0.0),
                    "whip" => (
                        params.get("direction").copied().unwrap_or(1.0),
                        0.0,
                        params
                    .get("blurAmount")
                    .or_else(|| params.get("blur"))
                    .copied()
                    .unwrap_or(30.0),
                    ),
                    "cross-zoom" => (0.0, 0.0, params.get("zoomAmount").copied().unwrap_or(200.0)),
                    "fi-pop-motion" | "fi-pull-motion" | "fi-spring-motion" | "fi-block-motion"
                    | "fi-film-roll" | "fi-mirror-impact" | "fi-stretch-wipe"
                    | "fi-plateau-wipe" => {
                        (params.get("intensity").copied().unwrap_or(50.0), 0.0, 0.0)
                    }
                    "fi-panel-wipe" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("panels").copied().unwrap_or(4.0),
                        0.0,
                    ),
                    "fi-shape-flow" => (0.0, params.get("shape").copied().unwrap_or(0.0), 0.0),
                    "fi-wave-impact" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("amplitude").copied().unwrap_or(50.0),
                        0.0,
                    ),
                    "vr-gradient-wipe" | "vr-iris-wipe" => {
                        (params.get("intensity").copied().unwrap_or(50.0), 0.0, 0.0)
                    }
                    "fi-motion-camera" => {
                        (0.0, params.get("cameraMove").copied().unwrap_or(0.0), 0.0)
                    }
                    "fi-slice" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("slices").copied().unwrap_or(8.0),
                        0.0,
                    ),
                    "fi-split-impact" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("orientation").copied().unwrap_or(0.0),
                        0.0,
                    ),
                    _ => (0.0, 0.0, 0.0),
                };
                let (p6, p7) = (0.0f32, 0.0f32);
                let pp: [f32; 8] = [
                    progress.clamp(0.0, 1.0) as f32,
                    p1 as f32,
                    p2 as f32,
                    p3 as f32,
                    w as f32,
                    h as f32,
                    p6 as f32,
                    p7 as f32,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("transform_ubo_{}", node_id)),
                    size: 32,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transform_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if CORE_TRANSFORM_KINDS.contains(&kind) => {
                let (mut variant, mut softness, mut direction, mut angle, mut bands) =
                    transform_variant(kind);
                if let Some(v) = params.get("direction") {
                    direction = *v as f32;
                }
                if let Some(v) = params.get("blur") {
                    softness = *v as f32;
                }
                if let Some(v) = params.get("bands") {
                    bands = *v as f32;
                }
                if let Some(v) = params.get("zoomAmount") {
                    angle = *v as f32;
                }
                if let Some(v) = params.get("u_zoomAmount") {
                    angle = *v as f32;
                }
                if self.transform_core_pipeline.is_none() {
                    self.create_transform_core_pipeline()?;
                }
                let arc = self
                    .transform_core_pipeline
                    .as_ref()
                    .context("Transform core pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    variant as f32,
                    softness as f32,
                    direction as f32,
                    angle as f32,
                    bands as f32,
                    0.0,
                    0.0,
                    0.0,
                    (w as f32 / h as f32),
                    0.0,
                    w as f32,
                    h as f32,
                    0.0,
                    0.0,
                    0.0,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("transform_core_ubo_{}", node_id)),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transform_core_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if DISTORTION_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::DISTORTION_FRAGMENT`. These are preview-accurate
                // (verified), not parameterized approximations.
                let strength =
                    if let Some(v) = params.get("intensity").or(params.get("u_intensity")) {
                        (*v as f32) / 100.0
                    } else {
                        0.5
                    };
                let segments = params
                    .get("segments")
                    .or(params.get("u_segments"))
                    .copied()
                    .unwrap_or(6.0) as f32;
                let block_size = params
                    .get("blockSize")
                    .or(params.get("u_blockSize"))
                    .copied()
                    .unwrap_or(20.0) as f32;
                let flicker_speed = params
                    .get("flickerSpeed")
                    .or(params.get("u_flickerSpeed"))
                    .copied()
                    .unwrap_or(5.0) as f32;
                let zoom_amount = params
                    .get("zoomAmount")
                    .or(params.get("u_zoomAmount"))
                    .copied()
                    .unwrap_or(150.0) as f32;
                let arc = self.get_or_create_distortion_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    strength,
                    w as f32,
                    h as f32,
                    segments,
                    block_size,
                    flicker_speed,
                    0.0,
                    0.0,
                    0.0, // dipR, dipG, dipB
                    0.0, // angle
                    zoom_amount,
                    0.0,
                    0.0,
                    0.0, // pad
                    0.0,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("distortion_ubo_{}", node_id)),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("distortion_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if PERSPECTIVE_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::PERSPECTIVE_FRAGMENT`. These are preview-accurate
                // (verified), not parameterized approximations.
                let strength =
                    if let Some(v) = params.get("intensity").or(params.get("u_intensity")) {
                        (*v as f32) / 100.0
                    } else {
                        0.5
                    };
                let panels = if let Some(v) = params.get("u_panels").or(params.get("panels")) {
                    *v as f32
                } else {
                    8.0
                };
                let arc = self.get_or_create_perspective_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    strength,
                    panels,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("perspective_ubo_{}", node_id)),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("perspective_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if OVERLAY_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::OVERLAY_FRAGMENT`. These are preview-accurate
                // (verified), not parameterized approximations.
                //
                // In Preview the editor control keys (`intensity`, `flashColor`)
                // do NOT match the GLSL uniform names (`u_intensity`,
                // `u_flashColor_*`), so Preview always renders with its
                // `defaultUniforms` (intensity=50, white flash). We feed the same
                // default values so Preview == Native exactly.
                let intensity =
                    if let Some(v) = params.get("intensity").or(params.get("u_intensity")) {
                        *v as f32
                    } else {
                        50.0
                    };
                let arc = self.get_or_create_overlay_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    intensity,
                    w as f32,
                    h as f32,
                    1.0,
                    1.0,
                    1.0,
                    1.0, // flashColor (white default, matches Preview)
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("overlay_ubo_{}", node_id)),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("overlay_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if WIPE_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::WIPE_FRAGMENT`. Previously rendered by the
                // parameterized Mask-Wipe Core (approximation).
                let (def_bands, def_softness, def_orientation, def_width, def_height) = match kind {
                    "checkerboard" => (0.0, 0.0, 0.0, 50.0, 50.0),
                    "random-blocks" => (0.0, 0.0, 0.0, 30.0, 30.0),
                    "vr-random-blocks" => (0.0, 0.0, 0.0, 30.0, 30.0),
                    "random-wipe" => (0.0, 0.0, 0.0, 0.0, 0.0),
                    _ => (4.0, 0.0, 0.0, 0.0, 0.0),
                };
                let bands = params
                    .get("u_bands")
                    .or_else(|| params.get("bands"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_bands);
                let softness = params
                    .get("u_softness")
                    .or_else(|| params.get("softness"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_softness);
                let orientation = params
                    .get("u_orientation")
                    .or_else(|| params.get("orientation"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_orientation);
                let width = params
                    .get("u_width")
                    .or_else(|| params.get("width"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_width);
                let height = params
                    .get("u_height")
                    .or_else(|| params.get("height"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_height);
                let arc = self.get_or_create_wipe_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    bands,
                    softness,
                    orientation,
                    w as f32,
                    h as f32,
                    width,
                    height,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("wipe_ubo_{}", node_id)),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "additive-dissolve" => {
                if self.additive_dissolve_pipeline.is_none() {
                    self.create_dissolve_pipeline(true)?;
                }
                let arc = self
                    .additive_dissolve_pipeline
                    .as_ref()
                    .context("Additive dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("transition_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&dp[..]));

                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transition_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "push" => {
                if self.push_pipeline.is_none() {
                    self.create_push_pipeline()?;
                }
                let arc = self
                    .push_pipeline
                    .as_ref()
                    .context("Push pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;

                let direction = params.get("direction").copied().unwrap_or(0.0);
                let pp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, direction as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("push_ubo_{}", node_id)),
                    size: 8,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));

                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("push_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "cross-dissolve" => {
                if self.dissolve_pipeline.is_none() {
                    self.create_dissolve_pipeline(false)?;
                }
                let arc = self
                    .dissolve_pipeline
                    .as_ref()
                    .context("Dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("transition_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&dp[..]));

                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transition_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "wipe" => {
                if self.wipe_pipeline.is_none() {
                    self.create_wipe_pipeline()?;
                }
                let arc = self
                    .wipe_pipeline
                    .as_ref()
                    .context("Wipe pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let direction = params.get("direction").copied().unwrap_or(0.0);
                let softness = params.get("softness").copied().unwrap_or(0.0);
                let pp: [f32; 3] = [
                    progress.clamp(0.0, 1.0) as f32,
                    direction as f32,
                    softness as f32,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("wipe_ubo_{}", node_id)),
                    size: 12,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "circle" | "iris-round" => {
                if self.iris_circle_pipeline.is_none() {
                    self.create_iris_circle_pipeline()?;
                }
                let arc = self
                    .iris_circle_pipeline
                    .as_ref()
                    .context("Iris circle pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                // The aspect ratio, so the reveal is a CIRCLE and reaches the
                // farthest corner at progress 1 (the CPU renderer and the
                // GLSL reference use the same law).
                let aspect = if h > 0 { w as f32 / h as f32 } else { 1.0 };
                let pp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, aspect];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("iris_circle_ubo_{}", node_id)),
                    size: 8,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_circle_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "iris-box" | "rectangle" => {
                if self.iris_box_pipeline.is_none() {
                    self.create_iris_box_pipeline()?;
                }
                let arc = self
                    .iris_box_pipeline
                    .as_ref()
                    .context("Iris box pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("iris_box_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_box_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "clockWipe" => {
                if self.clock_wipe_pipeline.is_none() {
                    self.create_clock_wipe_pipeline()?;
                }
                let arc = self
                    .clock_wipe_pipeline
                    .as_ref()
                    .context("Clock wipe pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let start_angle = params.get("startAngle").copied().unwrap_or(-90.0);
                // The aspect ratio, so the sweep is a true circle (the CPU
                // renderer and the GLSL reference use the same law).
                let aspect = if h > 0 { w as f32 / h as f32 } else { 1.0 };
                let pp: [f32; 3] = [
                    progress.clamp(0.0, 1.0) as f32,
                    start_angle as f32,
                    aspect,
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("clock_wipe_ubo_{}", node_id)),
                    size: 12,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("clock_wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "dip-to-black" => {
                if self.dip_to_black_pipeline.is_none() {
                    self.create_dip_to_black_pipeline()?;
                }
                let arc = self
                    .dip_to_black_pipeline
                    .as_ref()
                    .context("Dip to black pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("dip_to_black_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("dip_to_black_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "dip-to-white" => {
                if self.dip_to_white_pipeline.is_none() {
                    self.create_dip_to_white_pipeline()?;
                }
                let arc = self
                    .dip_to_white_pipeline
                    .as_ref()
                    .context("Dip to white pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                // The dip COLOUR (0..1 channels — the canonical convention).
                // The retired shader always dipped through white, so the
                // `dipColor` control did nothing.
                let dip_r = params.get("dipColorR").copied().unwrap_or(1.0) as f32;
                let dip_g = params.get("dipColorG").copied().unwrap_or(1.0) as f32;
                let dip_b = params.get("dipColorB").copied().unwrap_or(1.0) as f32;
                let pp: [f32; 4] = [
                    progress.clamp(0.0, 1.0) as f32,
                    dip_r.clamp(0.0, 1.0),
                    dip_g.clamp(0.0, 1.0),
                    dip_b.clamp(0.0, 1.0),
                ];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("dip_to_white_ubo_{}", node_id)),
                    size: 16,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("dip_to_white_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "star" => {
                if self.star_pipeline.is_none() {
                    self.create_star_pipeline()?;
                }
                let arc = self
                    .star_pipeline
                    .as_ref()
                    .context("Star pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("star_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("star_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "page-peel" => {
                if self.page_peel_pipeline.is_none() {
                    self.create_page_peel_pipeline()?;
                }
                let arc = self
                    .page_peel_pipeline
                    .as_ref()
                    .context("Page peel pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("page_peel_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("page_peel_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "page-turn" => {
                if self.page_turn_pipeline.is_none() {
                    self.create_page_turn_pipeline()?;
                }
                let arc = self
                    .page_turn_pipeline
                    .as_ref()
                    .context("Page turn pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("page_turn_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("page_turn_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "iris-diamond" => {
                if self.iris_diamond_pipeline.is_none() {
                    self.create_iris_diamond_pipeline()?;
                }
                let arc = self
                    .iris_diamond_pipeline
                    .as_ref()
                    .context("Iris diamond pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("iris_diamond_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_diamond_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "iris-cross" => {
                if self.iris_cross_pipeline.is_none() {
                    self.create_iris_cross_pipeline()?;
                }
                let arc = self
                    .iris_cross_pipeline
                    .as_ref()
                    .context("Iris cross pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("iris_cross_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&pp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_cross_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "fade" => {
                if self.dissolve_pipeline.is_none() {
                    self.create_dissolve_pipeline(false)?;
                }
                let arc = self
                    .dissolve_pipeline
                    .as_ref()
                    .context("Dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("transition_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&dp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transition_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "non-additive-dissolve" => {
                if self.non_additive_dissolve_pipeline.is_none() {
                    self.create_non_additive_pipeline()?;
                }
                let arc = self
                    .non_additive_dissolve_pipeline
                    .as_ref()
                    .context("Non-additive dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("non_additive_ubo_{}", node_id)),
                    size: 4,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&dp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("non_additive_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "film-dissolve" => {
                if self.film_dissolve_pipeline.is_none() {
                    self.create_film_dissolve_pipeline()?;
                }
                let arc = self
                    .film_dissolve_pipeline
                    .as_ref()
                    .context("Film dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                // The panel's control is `u_exposure`; `exposure` is the
            // retired spelling, kept as an alias.
            let exposure = params
                .get("u_exposure")
                .or_else(|| params.get("exposure"))
                .copied()
                .unwrap_or(30.0);
                let dp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, exposure as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("film_dissolve_ubo_{}", node_id)),
                    size: 8,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&dp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("film_dissolve_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "fi-mosaic-impact" => {
                if self.fi_mosaic_impact_pipeline.is_none() {
                    self.create_fi_mosaic_impact_pipeline()?;
                }
                let arc = self
                    .fi_mosaic_impact_pipeline
                    .as_ref()
                    .context("FI mosaic impact pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let block_size = params.get("blockSize").copied().unwrap_or(30.0);
                let dp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, block_size as f32];
                let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("fi_mosaic_impact_ubo_{}", node_id)),
                    size: 8,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.device
                    .queue
                    .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&dp[..]));
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("fi_mosaic_impact_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: uniform_buf.as_entire_binding(),
                            },
                        ],
                    });
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            other_kind => {
                tracing::error!(
                    "[GPU] Transition '{}' reached default arm after normalization; forcing cross-dissolve fallback",
                    other_kind
                );
                return self.render_transition(
                    node_id,
                    input_a,
                    input_b,
                    progress,
                    "cross-dissolve",
                    params,
                    previous,
                );
            }
        }

        // Stage 11: Transition validation (diag)
        if diag_enabled() {
            let out_size = target.size();
            tracing::info!(
                "[GPU] Transition: node={}\n  Kind: {}\n  Progress: {:.2}\n  Input A: {}x{}\n  Input B: {}x{}\n  Output: {}x{}\n  Status: SUCCESS",
                node_id, kind, progress,
                tex_a.size().width, tex_a.size().height,
                tex_b.size().width, tex_b.size().height,
                out_size.width, out_size.height,
            );
        }

        Ok(Arc::new(target))
    }

    /// Mask: alpha-clip the input texture using rectangle or oval shapes.
    /// For multiple masks, each mask is applied sequentially (chained).
    fn render_mask(
        &mut self,
        node_id: &str,
        input: &Port,
        masks: &[MaskParams],
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_width: u32,
        frame_height: u32,
    ) -> Result<Arc<wgpu::Texture>> {
        if masks.is_empty() {
            let t = previous.get(&input.node_id).context(format!(
                "MaskNode '{}' input '{}' not found",
                node_id, input.node_id
            ))?;
            return Ok(Arc::clone(t));
        }

        if self.mask_pipeline.is_none() {
            self.create_mask_pipeline()?;
        }

        let arc = self
            .mask_pipeline
            .as_ref()
            .context("Mask pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;

        // Start with the input texture; accumulate UNION (max) coverage across all
        // masks into a running coverage texture so the original color is preserved
        // (chaining premultiplied outputs would intersect instead of union).
        let original = previous
            .get(&input.node_id)
            .context(format!(
                "MaskNode '{}' input '{} not found",
                node_id, input.node_id
            ))?
            .clone();
        let mut current = self
            .mask_zero
            .clone()
            .context("Mask zero texture not created")?;

        for (i, mask) in masks.iter().enumerate() {
            let (target, target_view) = self.create_render_target(
                frame_width,
                frame_height,
                &format!("mask_out_{}_{}", node_id, i),
            );

            let shape_code: f32 = match mask.shape {
                MaskShape::Oval => 0.0,
                MaskShape::Rectangle => 1.0,
                MaskShape::Custom => 2.0,
            };
            let uniform = shaders::MaskUniformParams::new(
                mask.x,
                mask.y,
                mask.width,
                mask.height,
                shape_code,
                mask.inverted,
                mask.feather_norm,
                mask.corner_radius,
                mask.opacity,
                mask.points.len() as u32,
                mask.expansion_norm,
            );
            let uniform_bytes = bytemuck::bytes_of(&uniform);

            let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("mask_ubo_{}_{}", node_id, i)),
                size: uniform_bytes.len() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.device
                .queue
                .write_buffer(&uniform_buf, 0, uniform_bytes);

            // Polygon vertex storage buffer. Bound only when the mask is a
            // custom polygon (at least 3 points); otherwise a 1-point dummy is
            // bound so the shader's always-present binding stays valid.
            let (poly_buf, poly_bytes): (wgpu::Buffer, Vec<f32>) = if mask.points.len() >= 3 {
                let flat: Vec<f32> = mask
                    .points
                    .iter()
                    .flat_map(|(x, y)| vec![*x as f32, *y as f32])
                    .collect();
                let b = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("mask_poly_{}_{}", node_id, i)),
                    size: (flat.len() * 4) as u64,
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                (b, flat)
            } else {
                let b = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("mask_poly_dummy_{}_{}", node_id, i)),
                    size: 8,
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                (b, vec![0.0f32, 0.0])
            };
            self.device
                .queue
                .write_buffer(&poly_buf, 0, bytemuck::cast_slice(&poly_bytes[..]));

            let src_view = original.create_view(&wgpu::TextureViewDescriptor::default());
            let cov_view = current.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("mask_bg_{}_{}", node_id, i)),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniform_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: poly_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(&cov_view),
                        },
                    ],
                });

            self.run_fullscreen_pass(
                pipeline,
                &target_view,
                &bind_group,
                frame_width,
                frame_height,
            );
            current = Arc::new(target);
        }

        Ok(current)
    }

    /// Composite: accumulate multiple layers with source-over alpha blending.
    fn render_composite(
        &mut self,
        node_id: &str,
        layers: &[CompositeLayer],
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_width: u32,
        frame_height: u32,
        frame_idx: u64,
        background_color: [f32; 4],
    ) -> Result<Arc<wgpu::Texture>> {
        if layers.is_empty() {
            let (tex, _) = self.create_render_target(
                frame_width,
                frame_height,
                &format!("composite_empty_{}", node_id),
            );
            return Ok(Arc::new(tex));
        }

        // DIAGNOSTIC: Composite layer dump (frame 0 only)
        if frame_idx == 0 {
            tracing::info!(
                "[COMPOSITE_LAYERS] frame=0 node={} count={}",
                node_id,
                layers.len(),
            );
            for (idx, layer) in layers.iter().enumerate() {
                let tex_info = previous
                    .get(&layer.input.node_id)
                    .map(|t| {
                        let s = t.size();
                        format!("tex_w={} tex_h={}", s.width, s.height)
                    })
                    .unwrap_or_else(|| "tex=NOT_FOUND".to_string());
                tracing::info!(
                    "[COMPOSITE_LAYER] frame=0 idx={} input_node={} z_index={} opacity={:.2} blend={:?} {}",
                    idx, layer.input.node_id, layer.z_index, layer.opacity, layer.blend_mode, tex_info,
                );
            }
            tracing::info!(
                "[COMPOSITE_DRAW_ORDER] frame=0 order=[{}]",
                layers
                    .iter()
                    .map(|l| l.input.node_id.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }

        // Create composite pipeline on first use
        if self.composite_pipeline.is_none() {
            let layout =
                self.device
                    .device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("composite_layout"),
                        entries: &[
                            wgpu::BindGroupLayoutEntry {
                                binding: 0,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
                                    view_dimension: wgpu::TextureViewDimension::D2,
                                    multisampled: false,
                                },
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 1,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
                                    view_dimension: wgpu::TextureViewDimension::D2,
                                    multisampled: false,
                                },
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 2,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 3,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Buffer {
                                    ty: wgpu::BufferBindingType::Uniform,
                                    has_dynamic_offset: false,
                                    min_binding_size: None,
                                },
                                count: None,
                            },
                        ],
                    });
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "fullscreen_quad",
                shaders::FULLSCREEN_QUAD_VERT,
            );
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "composite_frag",
                shaders::COMPOSITE_FRAGMENT,
            );
            let vert = self.shader("fullscreen_quad")?;
            let frag = self.shader("composite_frag")?;
            let pipe = self.build_fullscreen_pipeline(
                "composite_pipeline",
                vert,
                frag,
                "fs_composite",
                &layout,
            );
            self.composite_pipeline = Some(Arc::new((pipe, layout)));
        }

        // Compositor: placement-aware, while preserving the legacy behavior of
        // full-canvas stacks exactly. A bottom layer WITHOUT placement is
        // copied into the accumulator as an opaque seed â€” the dissolve opacity
        // semantics depend on this (the bottom full-canvas layer must act as an
        // opaque backdrop so a fade-out layer beneath a fade-in layer yields the
        // correct opaque mix). A bottom layer WITH placement (a text bbox
        // texture) cannot seed via a straight copy, so the accumulator starts
        // transparent and that layer composites with its source/destination
        // rect. Every layer after the seed runs through the same placement-aware
        // composite pass.
        let src0 = previous.get(&layers[0].input.node_id).context(format!(
            "Composite '{}' layer '{}' not found",
            node_id, layers[0].input.node_id
        ))?;
        let seed_w = src0.size().width;
        let seed_h = src0.size().height;
        // Invariant: any texture smaller than the canvas MUST specify its
        // placement. Without a dest_rect the shader samples at fullscreen UV
        // and would stretch the texture across the whole frame (the original
        // bbox-text distortion). This guards against future regressions.
        debug_assert!(
            layers[0].dest_rect.is_some()
                || (seed_w == frame_width && seed_h == frame_height),
            "composite layer '{}' source texture {}x{} is smaller than canvas {}x{} but has no dest_rect",
            layers[0].input.node_id, seed_w, seed_h, frame_width, frame_height,
        );
        let placed_seed = layers[0].dest_rect.is_some()
            || layers[0].source_rect.is_some()
            || layers[0].source_has_alpha;

        // Phase 1.3 diagnostic (gated by NATIVE_DIAG): state the composite
        // CONTRACT per layer — which layer is the opaque/bg SEED and which are
        // blended — alongside its z_index, opacity and blend_mode. A dissolve
        // pair must present the OUTGOING clip as the seed (idx 0, opacity 1.0,
        // Normal) and the INCOMING clip as a blended layer (opacity=progress,
        // LinearDodge). If the incoming ever shows up as the seed, or the
        // outgoing as the blend, this line names it. Emitted on frame 0 and on
        // any frame whose stack actually blends, so a 30 fps transition does
        // not flood the log once it settles.
        if std::env::var("NATIVE_DIAG").is_ok() {
            let any_blend = layers
                .iter()
                .skip(1)
                .any(|l| l.opacity < 0.999 || l.blend_mode != BlendMode::Normal);
            if frame_idx == 0 || any_blend {
                for (idx, layer) in layers.iter().enumerate() {
                    let role = if idx == 0 {
                        if placed_seed {
                            "seed-cleared-bg"
                        } else {
                            "seed-opaque-copy"
                        }
                    } else {
                        "blend"
                    };
                    tracing::info!(
                        target: "native_preview",
                        "[COMPOSITE_CONTRACT_DIAG] node={} frame={} idx={} role={} input_node={} z_index={} opacity={:.3} blend={:?} blend_param={:?} src_has_alpha={}",
                        node_id,
                        frame_idx,
                        idx,
                        role,
                        layer.input.node_id,
                        layer.z_index,
                        layer.opacity,
                        layer.blend_mode,
                        layer.blend_mode_param,
                        layer.source_has_alpha,
                    );
                }
            }
        }

        let (mut accum, mut accum_view) = self.create_render_target(
            frame_width,
            frame_height,
            &format!("composite_acc_{}", node_id),
        );
        if placed_seed {
            // Seed the accumulator with the SCENE BACKGROUND (not transparent
            // black): uncovered regions and glyph-edge matting must composite
            // against the project's background color, matching the CPU path.
            // Bytes are written raw into an Rgba8UnormSrgb texture, so convert
            // the graph's linear [0..1] back to encoded u8 here.
            let mut clear = vec![0u8; (frame_width * frame_height * 4) as usize];
            let bg_bytes = [
                (background_color[0] * 255.0).round() as u8,
                (background_color[1] * 255.0).round() as u8,
                (background_color[2] * 255.0).round() as u8,
                (background_color[3] * 255.0).round() as u8,
            ];
            for chunk in clear.chunks_exact_mut(4) {
                chunk.copy_from_slice(&bg_bytes);
            }
            self.write_texture_aligned(
                &accum,
                &clear,
                frame_width,
                frame_height,
                &format!("composite_clear_{}", node_id),
            );
        } else {
            let src_view = src0.create_view(&wgpu::TextureViewDescriptor::default());
            let pair = self.copy_pipeline()?;
            let bg = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("composite_copy_bg_{}", node_id)),
                    layout: &pair.1,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                });
            self.run_fullscreen_pass(&pair.0, &accum_view, &bg, frame_width, frame_height);
        }

        // DIAGNOSTIC: Readback after the seed (frame 0 only)
        if frame_idx == 0 {
            if let Ok(pixels) = self.readback_texture(&accum, 4, 4, frame_idx) {
                let (mut r_min, mut r_max) = (255u8, 0u8);
                let (mut g_min, mut g_max) = (255u8, 0u8);
                let (mut b_min, mut b_max) = (255u8, 0u8);
                let (mut a_min, mut a_max) = (255u8, 0u8);
                for chunk in pixels.chunks(4) {
                    r_min = r_min.min(chunk[0]);
                    r_max = r_max.max(chunk[0]);
                    g_min = g_min.min(chunk[1]);
                    g_max = g_max.max(chunk[1]);
                    b_min = b_min.min(chunk[2]);
                    b_max = b_max.max(chunk[2]);
                    a_min = a_min.min(chunk[3]);
                    a_max = a_max.max(chunk[3]);
                }
                tracing::info!(
                    "[COMPOSITE_READBACK] frame=0 after_seed src={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    layers[0].input.node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
        }

        let (tex_b, view_b) = self.create_render_target(
            frame_width,
            frame_height,
            &format!("composite_buf_b_{}", node_id),
        );
        let mut accum2 = tex_b;
        let mut accum2_view = view_b;

        let arc = self
            .composite_pipeline
            .as_ref()
            .context("Composite pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;

        // A placed seed layer composites first (starting from the transparent
        // accumulator); an unplaced seed was already copied, so start at layer 1.
        let start_idx = if placed_seed { 0 } else { 1 };
        for (loop_idx, layer) in layers[start_idx..].iter().enumerate() {
            let idx = start_idx + loop_idx;
            let src_tex = previous.get(&layer.input.node_id).context(format!(
                "Composite '{}' layer '{}' not found",
                node_id, layer.input.node_id
            ))?;
            let src_w = src_tex.size().width;
            let src_h = src_tex.size().height;

            debug_assert!(
                layer.dest_rect.is_some()
                    || (src_w == frame_width && src_h == frame_height),
                "composite layer '{}' source texture {}x{} is smaller than canvas {}x{} but has no dest_rect",
                layer.input.node_id, src_w, src_h, frame_width, frame_height,
            );

            let src_rect = match layer.source_rect {
                Some(r) => [r.x as f32, r.y as f32, r.width as f32, r.height as f32],
                None => [0.0, 0.0, src_w as f32, src_h as f32],
            };
            let dst_rect = match layer.dest_rect {
                Some(r) => [r.x as f32, r.y as f32, r.width as f32, r.height as f32],
                None => [0.0, 0.0, frame_width as f32, frame_height as f32],
            };

            let src_view = src_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let dst_view = accum.create_view(&wgpu::TextureViewDescriptor::default());

            let blend_num = blend_mode_to_f32(&layer.blend_mode);
            // Dissolve carries per-clip hash seed (0..1); HSL previously used 0.5 (now W3C, unused).
            let blend_param: f32 = if let Some(p) = layer.blend_mode_param {
                p as f32
            } else {
                match layer.blend_mode {
                    BlendMode::Dissolve => 0.5,
                    BlendMode::Hue
                    | BlendMode::Saturation
                    | BlendMode::Color
                    | BlendMode::Luminosity => 0.5,
                    _ => 0.0,
                }
            };
            let params = shaders::CompositeParams::new(
                frame_width as f32,
                frame_height as f32,
                src_rect,
                dst_rect,
                layer.opacity.clamp(0.0, 1.0) as f32,
                blend_num,
                blend_param,
            );
            let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("composite_ubo_{}", node_id)),
                size: std::mem::size_of::<shaders::CompositeParams>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.device
                .queue
                .write_buffer(&uniform_buf, 0, bytemuck::bytes_of(&params));

            let bind_group = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("composite_bg_{}", node_id)),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&dst_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: uniform_buf.as_entire_binding(),
                        },
                    ],
                });

            self.run_fullscreen_pass(
                pipeline,
                &accum2_view,
                &bind_group,
                frame_width,
                frame_height,
            );
            std::mem::swap(&mut accum, &mut accum2);
            std::mem::swap(&mut accum_view, &mut accum2_view);

            // DIAGNOSTIC: Readback after each composite pass (frame 0 only)
            if frame_idx == 0 {
                if let Ok(pixels) = self.readback_texture(&accum, 4, 4, frame_idx) {
                    let (mut r_min, mut r_max) = (255u8, 0u8);
                    let (mut g_min, mut g_max) = (255u8, 0u8);
                    let (mut b_min, mut b_max) = (255u8, 0u8);
                    let (mut a_min, mut a_max) = (255u8, 0u8);
                    for chunk in pixels.chunks(4) {
                        r_min = r_min.min(chunk[0]);
                        r_max = r_max.max(chunk[0]);
                        g_min = g_min.min(chunk[1]);
                        g_max = g_max.max(chunk[1]);
                        b_min = b_min.min(chunk[2]);
                        b_max = b_max.max(chunk[2]);
                        a_min = a_min.min(chunk[3]);
                        a_max = a_max.max(chunk[3]);
                    }
                    tracing::info!(
                        "[COMPOSITE_READBACK] frame=0 after_layer{} src={} dst=({:.0},{:.0},{:.0},{:.0}) R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                        idx + 1, layer.input.node_id, dst_rect[0], dst_rect[1], dst_rect[2], dst_rect[3],
                        r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                    );
                }
            }
        }

        Ok(Arc::new(accum))
    }

    /// Adjustment layer: run effects over the accumulated frame.
    fn render_adjustment(
        &mut self,
        node_id: &str,
        input: &Port,
        effects: &[EffectOp],
        _opacity: f64,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_width: u32,
        frame_height: u32,
    ) -> Result<Arc<wgpu::Texture>> {
        if effects.is_empty() {
            return self.render_copy(node_id, input, previous);
        }
        // Create a copy of the input and apply effects (same pattern as effect_stack)
        let src_texture = previous.get(&input.node_id).context(format!(
            "Adjustment '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_w = frame_width;
        let src_h = frame_height;

        let (mut current_tex, mut current_view) =
            self.create_render_target(src_w, src_h, &format!("adj_input_{}", node_id));
        {
            let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let pair = self.copy_pipeline()?;
            let bg = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("adj_copy_bg_{}", node_id)),
                    layout: &pair.1,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                });
            self.run_fullscreen_pass(&pair.0, &current_view, &bg, src_w, src_h);
        }

        for (i, effect) in effects.iter().enumerate() {
            let pair = self.effect_pipeline(effect)?;
            let (ref pipeline, ref layout) = *pair;

            let (next_tex, next_view) =
                self.create_render_target(src_w, src_h, &format!("adj_effect_{}_{}", node_id, i));

            let params_vec = self.build_effect_params(effect);
            let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("adj_effect_ubo_{}_{}", node_id, i)),
                size: params_vec.len() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.device.queue.write_buffer(&uniform_buf, 0, &params_vec);

            let input_view = current_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("adj_effect_bg_{}_{}", node_id, i)),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&input_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniform_buf.as_entire_binding(),
                        },
                    ],
                });

            self.run_fullscreen_pass(pipeline, &next_view, &bind_group, src_w, src_h);
            drop(current_view);
            current_tex = next_tex;
            current_view = next_view;
        }

        Ok(Arc::new(current_tex))
    }

    // â”€â”€ Global grading pass â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    fn render_global_grading(
        &mut self,
        node_id: &str,
        input: &Port,
        params: &GlobalGradingParams,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "GlobalGrading '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_w = src_texture.size().width;
        let src_h = src_texture.size().height;

        // A disabled grading block is a no-op pass-through (the builder also
        // skips inserting the node entirely, this guards manual graphs).
        if !params.enabled {
            return Ok(Arc::clone(src_texture));
        }

        let (target, target_view) =
            self.create_render_target(src_w, src_h, &format!("grading_out_{}", node_id));

        let pair = self.grading_pipeline()?;
        let (ref pipeline, ref layout) = *pair;

        let uniform_vec = params.to_uniform_vec();
        let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("grading_ubo_{}", node_id)),
            size: (uniform_vec.len() * 4) as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.device
            .queue
            .write_buffer(&uniform_buf, 0, bytemuck::cast_slice(&uniform_vec[..]));

        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("grading_bg_{}", node_id)),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform_buf.as_entire_binding(),
                    },
                ],
            });

        self.run_fullscreen_pass(pipeline, &target_view, &bind_group, src_w, src_h);
        Ok(Arc::new(target))
    }

    // â”€â”€ Perspective pipeline helpers (faithful, one-shader-per-kind ports) â”€â”€â”€â”€â”€â”€â”€

    fn get_or_create_perspective_pipeline(&mut self, kind: &str) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.perspective_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("perspective_layout_{}", kind)),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let fs_source = shaders::PERSPECTIVE_FRAGMENT.to_string();
        let frag_name = format!("perspective_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = perspective_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("perspective_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.perspective_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    fn get_or_create_distortion_pipeline(&mut self, kind: &str) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.distortion_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("distortion_layout_{}", kind)),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let fs_source = shaders::DISTORTION_FRAGMENT.to_string();
        let frag_name = format!("distortion_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = distortion_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("distortion_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.distortion_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    fn get_or_create_overlay_pipeline(&mut self, kind: &str) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.overlay_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("overlay_layout_{}", kind)),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let fs_source = shaders::OVERLAY_FRAGMENT.to_string();
        let frag_name = format!("overlay_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = overlay_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("overlay_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.overlay_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    fn get_or_create_wipe_pipeline(&mut self, kind: &str) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.wipe_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("wipe_layout_{}", kind)),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let fs_source = shaders::WIPE_PORTS_FRAGMENT.to_string();
        let frag_name = format!("wipe_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = wipe_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("wipe_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.wipe_pipelines.insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    fn get_or_create_transform_pipeline(&mut self, kind: &str) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.transform_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("transform_layout_{}", kind)),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let fs_source = shaders::TRANSFORM_TRANSITION_FRAGMENT.to_string();
        let frag_name = format!("transform_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = transform_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("transform_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.transform_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    fn grading_pipeline(&mut self) -> Result<Arc<PipelinePair>> {
        if let Some(ref arc) = self.grading_pipeline {
            return Ok(Arc::clone(arc));
        }

        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("grading_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });

        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "global_grading_frag",
            shaders::GLOBAL_GRADING_FRAG,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("global_grading_frag")?;
        let pipe =
            self.build_fullscreen_pipeline("grading_pipeline", vert, frag, "fs_grading", &layout);

        let pair = Arc::new((pipe, layout));
        self.grading_pipeline = Some(pair.clone());
        Ok(pair)
    }

    // â”€â”€ Effect pipeline helpers â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    fn effect_pipeline(&mut self, effect: &EffectOp) -> Result<Arc<PipelinePair>> {
        let key = effect.kind.clone();
        if let Some(ref arc) = self.effect_pipelines.get(&key) {
            return Ok(Arc::clone(arc));
        }

        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("effect_layout_{}", key)),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });

        let fs_source = Self::effect_fragment_shader(effect)?;
        let frag_name = format!("effect_frag_{}", &key);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let pipe = self.build_fullscreen_pipeline(
            &format!("effect_pipeline_{}", key),
            vert,
            frag,
            "fs_effect",
            &layout,
        );

        let pair = Arc::new((pipe, layout));
        self.effect_pipelines.insert(key, pair.clone());
        Ok(pair)
    }

    fn effect_fragment_shader(effect: &EffectOp) -> Result<String> {
        let header = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct EffectParams {
    p0: f32, p1: f32, p2: f32, p3: f32,
    p4: f32, p5: f32, p6: f32, p7: f32,
    p8: f32, p9: f32, p10: f32, p11: f32,
    p12: f32, p13: f32, p14: f32, p15: f32,
    p16: f32, p17: f32, p18: f32, p19: f32,
    // ── Lumetri Phase B extension (packed vec4s, 976 bytes total) ──
    l_wheel_s: vec4<f32>,    // 80: shadows RGB + pad
    l_wheel_m: vec4<f32>,    // 96: midtones RGB + pad
    l_wheel_h: vec4<f32>,    // 112: highlights RGB + pad
    l_creative: vec4<f32>,   // 128: creativeSat, vibrance, fadedFilm, sharpen
    l_tint_a: vec4<f32>,     // 144: shadowTint RGB + pad
    l_tint_b: vec4<f32>,     // 160: highlightTint RGB + pad
    l_vig_a: vec4<f32>,      // 176: tintBalance, vigEnabled, vigInvert, vigAmount
    l_vig_b: vec4<f32>,      // 192: vigMid, vigRound, vigFeather, hslEnabled
    l_hsl_a: vec4<f32>,      // 208: hslInvert, hslSharpen, hueMin, hueMax
    l_hsl_b: vec4<f32>,      // 224: satMin, satMax, lumMin, lumMax
    l_hsl_color: vec4<f32>,  // 240: color RGB, hslSaturation
    l_hsl_c: vec4<f32>,      // 256: hslContrast, hslTemperature, hslTint, hslDenoise
    l_hsl_d: vec4<f32>,      // 272: hslBlur + pad
    l_rgb_counts: vec4<f32>, // 288: rgb curve counts (master, red, green, blue)
    l_rgb_pts: array<vec4<f32>, 16>, // 304: 4 ch × 8 pts × (x,y) as vec4 pairs
    l_hs_counts: vec4<f32>,  // 560: hueVsSat, hueVsHue, hueVsLuma, lumaVsSat
    l_hs_counts2: vec4<f32>, // 576: satVsSat + pad
    l_hs_pts: array<vec4<f32>, 25>, // 592: 5 curves × 10 pts × (x,y) as vec4 pairs
};
@group(0) @binding(2) var<uniform> params: EffectParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn srgb_to_linear(c: f32) -> f32 {
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn linear_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

// Rgba8UnormSrgb textures auto-decode sRGB->linear on textureSample. Effects
// operate on the stored display values (byte space), matching the CPU renderer
// and the browser preview, so re-encode the sample to recover them.
fn sample_byte(uv: vec2<f32>) -> vec4<f32> {
    let s = textureSample(input_texture, input_sampler, uv);
    return vec4(linear_to_srgb(s.r), linear_to_srgb(s.g), linear_to_srgb(s.b), s.a);
}

// The effect result is in byte space; pre-decode so the sRGB render target
// store reproduces the exact byte values.
fn emit_byte(rgb: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4(srgb_to_linear(rgb.r), srgb_to_linear(rgb.g), srgb_to_linear(rgb.b), a);
}

@fragment
fn fs_effect(input: VertexOutput) -> @location(0) vec4<f32> {
";

        let body = match effect.kind.as_str() {
            "brightness" => {
                r"
    let c = sample_byte(input.uv);
    let amount = params.p0;
    return emit_byte(clamp(c.rgb * amount, vec3(0.0), vec3(1.0)), c.a);
"
            }
            "contrast" => {
                r"
    let c = sample_byte(input.uv);
    let amount = params.p0;
    let midpoint = vec3(0.5);
    return emit_byte(clamp(midpoint + (c.rgb - midpoint) * amount, vec3(0.0), vec3(1.0)), c.a);
"
            }
            "saturate" | "saturation" => {
                r"
    let c = sample_byte(input.uv);
    let amount = params.p0;
    let gray = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));
    return emit_byte(clamp(mix(vec3(gray), c.rgb, amount), vec3(0.0), vec3(1.0)), c.a);
"
            }
            "hue-rotate" => {
                r"
    let c = sample_byte(input.uv);
    let angle = params.p0 * 3.14159265 / 180.0;
    let cos_a = cos(angle);
    let sin_a = sin(angle);
    let hue_mat = mat3x3(
        vec3(0.213, 0.715, 0.072),
        vec3(0.213, 0.715, 0.072),
        vec3(0.213, 0.715, 0.072)
    ) + cos_a * mat3x3(
        vec3(0.787, -0.715, -0.072),
        vec3(-0.213, 0.285, -0.072),
        vec3(-0.213, -0.715, 0.928)
    ) + sin_a * mat3x3(
        vec3(0.213, -0.715, 0.928),
        vec3(0.787, 0.285, -0.072),
        vec3(-0.213, 0.715, -0.072)
    );
    let rotated = c.rgb * hue_mat;
    return emit_byte(clamp(rotated, vec3(0.0), vec3(1.0)), c.a);
"
            }
            "sepia" => {
                r"
    let c = sample_byte(input.uv);
    let amount = params.p0;
    let sepia = vec3(
        dot(c.rgb, vec3(0.393, 0.769, 0.189)),
        dot(c.rgb, vec3(0.349, 0.686, 0.168)),
        dot(c.rgb, vec3(0.272, 0.534, 0.131))
    );
    return emit_byte(clamp(mix(c.rgb, sepia, amount), vec3(0.0), vec3(1.0)), c.a);
"
            }
            "grayscale" => {
                r"
    let c = sample_byte(input.uv);
    let amount = params.p0;
    let gray = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));
    return emit_byte(mix(c.rgb, vec3(gray), amount), c.a);
"
            }
            "invert" => {
                r"
    let c = sample_byte(input.uv);
    let amount = params.p0;
    return emit_byte(mix(c.rgb, vec3(1.0) - c.rgb, amount), c.a);
"
            }
            "tint" => {
                r"
    let c = sample_byte(input.uv);
    // Duotone mapping identical to the browser preview (applyTintEffect):
    // luminance 0 -> tintBlack, luminance 1 -> tintWhite, blended by amount.
    let tint_black = vec3(params.p0, params.p1, params.p2);
    let tint_white = vec3(params.p3, params.p4, params.p5);
    let amount = params.p6;
    let l = dot(c.rgb, vec3(0.299, 0.587, 0.114));
    let tinted = mix(tint_black, tint_white, l);
    return emit_byte(mix(c.rgb, tinted, amount), c.a);
"
            }
            "blur" | "gaussian-blur" => {
                r"
    // Ported 1:1 from the preview's applyGaussianBlur (gpu-video-wrapper.tsx).
    // True-PSF kernel: weights come from the tap's ACTUAL texel distance
    // (d = |offset| * spacing), spacing = max(0.5, sigma/2) keeps >= 2 taps per
    // sigma so the lattice never undersamples the image (the old index-weighted
    // lattice spaced taps sigma texels apart -> moire/net at full resolution),
    // and the span ±3*sigma captures 99.7% of the distribution.
    let radius = params.p0;
    let dims = params.p1;
    let repeat_edge = params.p2 > 0.5;
    let tex_size = vec2<f32>(textureDimensions(input_texture));
    let texel = 1.0 / tex_size;
    if (radius < 0.001) {
        let c0 = sample_byte(input.uv);
        return emit_byte(c0.rgb, c0.a);
    }
    let sigma = max(0.5, radius * 0.15);
    let spacing = max(0.5, sigma * 0.5);
    let taps = clamp(ceil(sigma * 3.0 / spacing), 1.0, 15.0);
    let horizontal_only = dims > 0.5 && dims < 1.5;
    let vertical_only = dims > 1.5;
    var sum = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var total = 0.0;
    for (var y = -15.0; y <= 15.0; y += 1.0) {
        for (var x = -15.0; x <= 15.0; x += 1.0) {
            if (x > taps || -x > taps || y > taps || -y > taps) { continue; }
            if (horizontal_only && y != 0.0) { continue; }
            if (vertical_only && x != 0.0) { continue; }
            let d2 = (x * x + y * y) * spacing * spacing;
            let w = exp(-d2 / (2.0 * sigma * sigma));
            let sample_uv = input.uv + vec2<f32>(x, y) * texel * spacing;
            var take = true;
            var uv2 = sample_uv;
            if (repeat_edge) {
                uv2 = clamp(sample_uv, vec2<f32>(0.0), vec2<f32>(1.0));
            } else if (sample_uv.x < 0.0 || sample_uv.x > 1.0 || sample_uv.y < 0.0 || sample_uv.y > 1.0) {
                take = false;
            }
            if (take) {
                // Alpha averages too: text/overlay textures carry their edges
                // in alpha, and CSS blur softens the composited element.
                sum = sum + sample_byte(uv2) * w;
                total = total + w;
            }
        }
    }
    let tw = max(total, 0.001);
    return emit_byte(sum.rgb / tw, sum.a / tw);
"
            }
            "sharpen" => {
                r"
    // Ported 1:1 from the preview's standalone sharpen: 2-texel Laplacian,
    // amount = sharpenAmount * 0.1 (canonical sharpen is sharpenAmount/100,
    // so the preview scale is sharpen * 10 * 0.1 = sharpen).
    let tex_size = vec2<f32>(textureDimensions(input_texture));
    let texel = 1.0 / tex_size;
    let c = sample_byte(input.uv);
    let l = sample_byte(input.uv - vec2(texel.x * 2.0, 0.0));
    let r = sample_byte(input.uv + vec2(texel.x * 2.0, 0.0));
    let t = sample_byte(input.uv - vec2(0.0, texel.y * 2.0));
    let b = sample_byte(input.uv + vec2(0.0, texel.y * 2.0));
    let laplacian = c.rgb - (l.rgb + r.rgb + t.rgb + b.rgb) * 0.25;
    let amount = params.p0 * 10.0;
    return emit_byte(clamp(c.rgb + laplacian * amount, vec3(0.0), vec3(1.0)), c.a);
"
            }
            "color-balance" => {
                r"
    // Ported 1:1 from the preview's color-balance section: smoothstep tonal
    // masks (Rec.709 luma), normalized weights, additive offsets in -1..1.
    let c = sample_byte(input.uv);
    let shadow_off = vec3(params.p0, params.p1, params.p2);
    let midtone_off = vec3(params.p3, params.p4, params.p5);
    let highlight_off = vec3(params.p6, params.p7, params.p8);
    let luma = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));
    var shadow_mask = 1.0 - smoothstep(0.18, 0.45, luma);
    var highlight_mask = smoothstep(0.55, 0.82, luma);
    var midtone_mask = smoothstep(0.20, 0.45, luma) * (1.0 - smoothstep(0.55, 0.80, luma));
    let total_weight = shadow_mask + midtone_mask + highlight_mask + 1e-6;
    shadow_mask = shadow_mask / total_weight;
    midtone_mask = midtone_mask / total_weight;
    highlight_mask = highlight_mask / total_weight;
    let out = c.rgb + shadow_off * shadow_mask + midtone_off * midtone_mask + highlight_off * highlight_mask;
    return emit_byte(clamp(out, vec3(0.0), vec3(1.0)), c.a);
"
            }
            "extract" => {
                r"
    let c = sample_byte(input.uv);
    let black_input = params.p0;
    let white_input = params.p1;
    let softness = params.p2;
    let inv = params.p3;
    let b = clamp(black_input / 255.0, 0.0, 1.0);
    let w = clamp(white_input / 255.0, 0.0, 1.0);
    let s = clamp(softness / 200.0, 0.0, 0.5);
    let l = (0.299 * c.r + 0.587 * c.g + 0.114 * c.b);
    let low_edge0 = b - s; let low_edge1 = b + s;
    let t1 = clamp((l - low_edge0) / (low_edge1 - low_edge0), 0.0, 1.0);
    let low_mask = t1 * t1 * (3.0 - 2.0 * t1);
    let high_edge0 = w - s; let high_edge1 = w + s;
    let t2 = clamp((l - high_edge0) / (high_edge1 - high_edge0), 0.0, 1.0);
    let high_mask = 1.0 - t2 * t2 * (3.0 - 2.0 * t2);
    let alpha = select(low_mask * high_mask, 1.0 - low_mask * high_mask, inv > 0.5);
    let out = l * alpha;
    return emit_byte(vec3(out), c.a);
"
            }
            "lumetri-color" => {
                r"
    // ═══ Lumetri Color — full per-clip pipeline (preview order) ═══
    // Ported 1:1 from gpu-video-wrapper.tsx: temp → tint → exposure →
    // contrast → saturation → RGB curves → hue/sat curves → creative
    // sharpen → color wheels → tonal (blacks/shadows/highlights/whites) →
    // creative → HSL secondary → vignette. `lum0` is the luma captured
    // BEFORE grading; the preview uses it for the saturation mixes and all
    // tonal/tint masks.
    let c = sample_byte(input.uv);
    var rgb = c.rgb;
    let lum0 = dot(rgb, vec3(0.2126, 0.7152, 0.0722));

    // ── Basic: white balance ──
    if (params.p7 != 0.0) {
        rgb.r = clamp(rgb.r + params.p7 * 0.0008, 0.0, 1.0);
        rgb.b = clamp(rgb.b - params.p7 * 0.001, 0.0, 1.0);
    }
    if (params.p8 != 0.0) {
        let tint_shift = params.p8 * 0.0004;
        rgb = clamp(vec3<f32>(rgb.r - tint_shift, rgb.g + tint_shift * 2.0, rgb.b - tint_shift), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    // ── Basic: light ──
    if (params.p0 != 0.0) {
        rgb = rgb * (1.0 + params.p0 * 0.05);
    }
    if (params.p1 != 0.0) {
        rgb = (rgb - vec3<f32>(0.5, 0.5, 0.5)) * (1.0 + params.p1 * 0.0004) + vec3<f32>(0.5, 0.5, 0.5);
    }
    // ── Basic: saturation (mix against pre-grading luma) ──
    rgb = vec3<f32>(lum0) + (rgb - vec3<f32>(lum0)) * params.p6;

    // ── RGB curves (TRUE per-channel piecewise-linear) ──
    if (params.l_rgb_counts.x > 0.5) {
        rgb.r = lc_rgb_curve(params.l_rgb_pts[0], params.l_rgb_pts[1], params.l_rgb_pts[2], params.l_rgb_pts[3], params.l_rgb_counts.x, rgb.r);
        rgb.g = lc_rgb_curve(params.l_rgb_pts[0], params.l_rgb_pts[1], params.l_rgb_pts[2], params.l_rgb_pts[3], params.l_rgb_counts.x, rgb.g);
        rgb.b = lc_rgb_curve(params.l_rgb_pts[0], params.l_rgb_pts[1], params.l_rgb_pts[2], params.l_rgb_pts[3], params.l_rgb_counts.x, rgb.b);
    }
    if (params.l_rgb_counts.y > 0.5) {
        rgb.r = lc_rgb_curve(params.l_rgb_pts[4], params.l_rgb_pts[5], params.l_rgb_pts[6], params.l_rgb_pts[7], params.l_rgb_counts.y, rgb.r);
    }
    if (params.l_rgb_counts.z > 0.5) {
        rgb.g = lc_rgb_curve(params.l_rgb_pts[8], params.l_rgb_pts[9], params.l_rgb_pts[10], params.l_rgb_pts[11], params.l_rgb_counts.z, rgb.g);
    }
    if (params.l_rgb_counts.w > 0.5) {
        rgb.b = lc_rgb_curve(params.l_rgb_pts[12], params.l_rgb_pts[13], params.l_rgb_pts[14], params.l_rgb_pts[15], params.l_rgb_counts.w, rgb.b);
    }

    // ── Hue/Saturation curves (all 5 types, preview quirks included) ──
    let hs0 = params.l_hs_counts.x;
    let hs1 = params.l_hs_counts.y;
    let hs2 = params.l_hs_counts.z;
    let hs3 = params.l_hs_counts.w;
    let hs4 = params.l_hs_counts2.x;
    if (hs0 > 0.5 || hs1 > 0.5 || hs2 > 0.5 || hs3 > 0.5 || hs4 > 0.5) {
        let hsl = lc_rgb2hsl(rgb);
        if (hsl.z >= 0.01) {
            let hue = hsl.x * 255.0;
            var sat_in = hsl.y;
            var luma_h = hsl.z;
            var hue_out = hsl.x;
            // 0: hueVsSat — S_out = S_in × f(H), red-damped.
            if (hs0 > 0.5) {
                let fh = lc_hs_hue(params.l_hs_pts[0], params.l_hs_pts[1], params.l_hs_pts[2], params.l_hs_pts[3], params.l_hs_pts[4], hs0, hue);
                var multiplier = clamp(1.0 + ((fh - 128.0) / 64.0), 0.0, 3.0);
                if ((hue < 30.0) || (hue > 225.0)) {
                    multiplier = mix(1.0, multiplier, 0.3);
                }
                sat_in = clamp(sat_in * multiplier, 0.0, 1.0);
            }
            // 1: hueVsHue — H_out = H_in + offset, red-damped.
            if (hs1 > 0.5) {
                let offset = lc_hs_hue(params.l_hs_pts[5], params.l_hs_pts[6], params.l_hs_pts[7], params.l_hs_pts[8], params.l_hs_pts[9], hs1, hue);
                var hue_shift = (offset - 128.0) / 255.0 * 0.6;
                if ((hue < 30.0) || (hue > 225.0)) {
                    hue_shift = hue_shift * 0.3;
                }
                hue_out = (hue_out + hue_shift + 1.0) % 1.0;
            }
            // 2: hueVsLuma — luma shift weighted by circular hue proximity.
            if (hs2 > 0.5) {
                let offset = clamp(lc_hs_linear(params.l_hs_pts[10], params.l_hs_pts[11], params.l_hs_pts[12], params.l_hs_pts[13], params.l_hs_pts[14], hs2, hue), 0.0, 255.0);
                let luma_shift = (offset - 128.0) / 255.0 * 1.0;
                let hue_weight = lc_hue_weight(params.l_hs_pts[10], params.l_hs_pts[11], params.l_hs_pts[12], params.l_hs_pts[13], params.l_hs_pts[14], hs2, hue);
                luma_h = clamp(luma_h + luma_shift * hue_weight, 0.0, 1.0);
            }
            // 3: lumaVsSat — S_out = S_in × f(L).
            if (hs3 > 0.5) {
                let fl = lc_hs_linear(params.l_hs_pts[15], params.l_hs_pts[16], params.l_hs_pts[17], params.l_hs_pts[18], params.l_hs_pts[19], hs3, luma_h * 255.0);
                let multiplier = clamp(0.5 + (fl / 255.0) * 1.0, 0.25, 1.5);
                sat_in = clamp(sat_in * multiplier, 0.0, 1.0);
            }
            // 4: satVsSat — S_out = S_in × f(S).
            if (hs4 > 0.5) {
                let fs = lc_hs_linear(params.l_hs_pts[20], params.l_hs_pts[21], params.l_hs_pts[22], params.l_hs_pts[23], params.l_hs_pts[24], hs4, sat_in * 255.0);
                let multiplier = clamp(0.5 + (fs / 255.0) * 1.0, 0.25, 1.5);
                sat_in = clamp(sat_in * multiplier, 0.0, 1.0);
            }
            rgb = clamp(lc_hsl2rgb(vec3<f32>(hue_out, sat_in, luma_h)), vec3<f32>(0.0), vec3<f32>(1.0));
        }
    }

    // ── Creative: sharpen (2-texel Laplacian, amount × 0.1) ──
    if (params.l_creative.w > 0.0) {
        let tex_size = vec2<f32>(textureDimensions(input_texture));
        let texel = 1.0 / tex_size;
        let sl = sample_byte(input.uv - vec2<f32>(texel.x * 2.0, 0.0)).rgb;
        let sr = sample_byte(input.uv + vec2<f32>(texel.x * 2.0, 0.0)).rgb;
        let st = sample_byte(input.uv - vec2<f32>(0.0, texel.y * 2.0)).rgb;
        let sb = sample_byte(input.uv + vec2<f32>(0.0, texel.y * 2.0)).rgb;
        let lap = rgb - (sl + sr + st + sb) * 0.25;
        rgb = clamp(rgb + lap * (params.l_creative.w * 0.1), vec3<f32>(0.0), vec3<f32>(1.0));
    }

    // ── Color wheels: luma-preserving chroma bias ──
    if (params.l_wheel_s.x != 0.0 || params.l_wheel_s.y != 0.0 || params.l_wheel_s.z != 0.0 ||
        params.l_wheel_m.x != 0.0 || params.l_wheel_m.y != 0.0 || params.l_wheel_m.z != 0.0 ||
        params.l_wheel_h.x != 0.0 || params.l_wheel_h.y != 0.0 || params.l_wheel_h.z != 0.0) {
        let y_w = dot(rgb, vec3(0.2126, 0.7152, 0.0722));
        let c_w = rgb - vec3<f32>(y_w);
        var ws = 1.0 - smoothstep(0.25, 0.45, y_w);
        var wh = smoothstep(0.55, 0.75, y_w);
        var wm = max(1.0 - ws - wh, 0.0);
        let weight_sum = ws + wm + wh + 1e-6;
        ws = ws / weight_sum;
        wm = wm / weight_sum;
        wh = wh / weight_sum;
        var bias_s = params.l_wheel_s.xyz * 0.01;
        var bias_m = params.l_wheel_m.xyz * 0.01;
        var bias_h = params.l_wheel_h.xyz * 0.01;
        bias_s = bias_s - vec3<f32>(dot(bias_s, vec3(0.2126, 0.7152, 0.0722)));
        bias_m = bias_m - vec3<f32>(dot(bias_m, vec3(0.2126, 0.7152, 0.0722)));
        bias_h = bias_h - vec3<f32>(dot(bias_h, vec3(0.2126, 0.7152, 0.0722)));
        bias_s = clamp(bias_s, vec3<f32>(-0.5), vec3<f32>(0.5));
        bias_m = clamp(bias_m, vec3<f32>(-0.5), vec3<f32>(0.5));
        bias_h = clamp(bias_h, vec3<f32>(-0.5), vec3<f32>(0.5));
        rgb = vec3<f32>(y_w) + (c_w + ws * bias_s + wm * bias_m + wh * bias_h);
        rgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    // ── Tonal range (masks use the PRE-grading luma, like the preview) ──
    let black_mask = 1.0 - smoothstep(0.0, 0.2, lum0);
    if (params.p5 != 0.0) {
        rgb = rgb + vec3<f32>(params.p5 * 0.01) * black_mask;
    }
    let shadow_mask = 1.0 - smoothstep(0.0, 0.5, lum0);
    if (params.p3 != 0.0) {
        rgb = rgb * (1.0 + params.p3 * 0.03 * shadow_mask);
    }
    let highlight_mask = smoothstep(0.4, 1.0, lum0);
    if (params.p2 != 0.0) {
        rgb = rgb * (1.0 + params.p2 * 0.005 * highlight_mask);
    }
    let white_mask = smoothstep(0.8, 1.0, lum0);
    if (params.p4 != 0.0) {
        rgb = rgb + vec3<f32>(params.p4 * 0.01) * white_mask;
    }

    // ── Creative: saturation / tints / vibrance / faded film ──
    if (params.l_creative.x != 100.0) {
        let csat = clamp(params.l_creative.x / 100.0, 0.0, 2.0);
        rgb = mix(vec3<f32>(lum0), rgb, csat);
    }
    var shadow_weight = 1.0;
    var highlight_weight = 1.0;
    if (params.l_vig_a.x != 0.0) {
        let balance = params.l_vig_a.x / 100.0;
        if (balance < 0.0) {
            shadow_weight = 1.0 + abs(balance);
            highlight_weight = 1.0 - abs(balance) * 0.5;
        } else {
            highlight_weight = 1.0 + abs(balance);
            shadow_weight = 1.0 - abs(balance) * 0.5;
        }
    }
    if (params.l_tint_a.x != 0.0 || params.l_tint_a.y != 0.0 || params.l_tint_a.z != 0.0) {
        let st_mask = (1.0 - lum0) * 0.9 * shadow_weight;
        let tint_color = vec3<f32>(
            -params.l_tint_a.x * 0.004 + params.l_tint_a.z * 0.002,
            params.l_tint_a.x * 0.004 - params.l_tint_a.y * 0.004,
            params.l_tint_a.y * 0.004 - params.l_tint_a.z * 0.002,
        );
        rgb = rgb + tint_color * st_mask;
    }
    if (params.l_tint_b.x != 0.0 || params.l_tint_b.y != 0.0 || params.l_tint_b.z != 0.0) {
        let ht_mask = lum0 * 0.9 * highlight_weight;
        let tint_color = vec3<f32>(
            -params.l_tint_b.x * 0.004 + params.l_tint_b.z * 0.002,
            params.l_tint_b.x * 0.004 - params.l_tint_b.y * 0.004,
            params.l_tint_b.y * 0.004 - params.l_tint_b.z * 0.002,
        );
        rgb = rgb + tint_color * ht_mask;
    }
    if (params.l_creative.y != 0.0) {
        let pixel_sat = abs(rgb.r - lum0) + abs(rgb.g - lum0) + abs(rgb.b - lum0);
        let vibrance_amount = params.l_creative.y * 0.01;
        let selective_boost = vibrance_amount * (1.0 - clamp(pixel_sat * 2.0, 0.0, 1.0));
        rgb = rgb + (rgb - vec3<f32>(lum0)) * selective_boost;
    }
    if (params.l_creative.z != 0.0) {
        let fade = params.l_creative.z * 0.001;
        rgb = rgb + vec3<f32>(fade * 0.08);
        rgb = (rgb - vec3<f32>(0.5)) * (1.0 - fade * 0.4) + vec3<f32>(0.5);
    }

    // ── HSL Secondary: key mask + correction (export applies corrections;
    // the preview's Show-Mask visualizations are editor-only) ──
    if (params.l_vig_b.w > 0.5) {
        var mask = lc_hsl_key_mask(input.uv, params.l_hsl_a.z, params.l_hsl_a.w, params.l_hsl_b.x, params.l_hsl_b.y, params.l_hsl_b.z, params.l_hsl_b.w, params.l_hsl_d.y);
        let total_r = min(floor(params.l_hsl_c.w * 0.25) + floor(params.l_hsl_d.x * 0.25), 25.0);
        if (total_r > 0.5) {
            mask = lc_hsl_cleaned_mask(input.uv, total_r, params.l_hsl_a.z, params.l_hsl_a.w, params.l_hsl_b.x, params.l_hsl_b.y, params.l_hsl_b.z, params.l_hsl_b.w, params.l_hsl_d.y);
        }
        let effective_mask = select(mask, 1.0 - mask, params.l_hsl_a.x > 0.5);
        if (mask > 0.001) {
            let hsl = lc_rgb2hsl(rgb);
            let pix_h = hsl.x;
            let pix_s = hsl.y;
            let pix_l = hsl.z;
            var corrected = rgb;
            // Color wheel: hue rotation driven by the (R-G) diff.
            if (params.l_hsl_color.x != 0.0 || params.l_hsl_color.y != 0.0 || params.l_hsl_color.z != 0.0) {
                let hue_shift = (params.l_hsl_color.x - params.l_hsl_color.y) * 0.005;
                let h_new = fract(pix_h + hue_shift + 1.0);
                corrected = lc_hsl2rgb(vec3<f32>(h_new, pix_s, pix_l));
            }
            if (params.l_hsl_color.w != 0.0) {
                let sat_gray = dot(corrected, vec3(0.2126, 0.7152, 0.0722));
                let sat_k = 1.0 + params.l_hsl_color.w * 0.015;
                corrected = mix(vec3<f32>(sat_gray), corrected, sat_k);
            }
            if (params.l_hsl_c.x != 0.0) {
                corrected = (corrected - vec3<f32>(0.5)) * (1.0 + params.l_hsl_c.x * 0.015) + vec3<f32>(0.5);
            }
            if (params.l_hsl_c.y != 0.0) {
                let temp_k = params.l_hsl_c.y * 0.008;
                corrected.r += temp_k * (1.0 - corrected.r);
                corrected.b -= temp_k * (1.0 - corrected.b);
            }
            if (params.l_hsl_c.z != 0.0) {
                let tint_k = params.l_hsl_c.z * 0.006;
                corrected.g -= tint_k * (1.0 - corrected.g);
                corrected.r += tint_k * 0.5 * (1.0 - corrected.r);
                corrected.b += tint_k * 0.5 * (1.0 - corrected.b);
            }
            if (params.l_hsl_a.y > 0.5) {
                let tex_size = vec2<f32>(textureDimensions(input_texture));
                let px = 1.0 / tex_size;
                var blur = vec3<f32>(0.0);
                blur = blur + sample_byte(input.uv + vec2<f32>(-px.x, -px.y)).rgb;
                blur = blur + sample_byte(input.uv + vec2<f32>(0.0, -px.y)).rgb;
                blur = blur + sample_byte(input.uv + vec2<f32>(px.x, -px.y)).rgb;
                blur = blur + sample_byte(input.uv + vec2<f32>(-px.x, 0.0)).rgb;
                blur = blur + sample_byte(input.uv).rgb * 4.0;
                blur = blur + sample_byte(input.uv + vec2<f32>(px.x, 0.0)).rgb;
                blur = blur + sample_byte(input.uv + vec2<f32>(-px.x, px.y)).rgb;
                blur = blur + sample_byte(input.uv + vec2<f32>(0.0, px.y)).rgb;
                blur = blur + sample_byte(input.uv + vec2<f32>(px.x, px.y)).rgb;
                blur = blur / 12.0;
                corrected = corrected + (corrected - blur) * (params.l_hsl_a.y * 0.01);
                corrected = clamp(corrected, vec3<f32>(0.0), vec3<f32>(1.0));
            }
            rgb = mix(rgb, corrected, effective_mask);
        }
    }

    // ── Vignette ──
    if (params.l_vig_a.y > 0.5 && params.l_vig_a.w != 0.0) {
        let centered = input.uv - vec2<f32>(0.5, 0.5);
        let round_f = 1.0 + (params.l_vig_b.y / 100.0);
        let adjusted = centered * vec2<f32>(1.0, round_f);
        let dist = length(adjusted) * 2.0;
        let inner_edge = params.l_vig_b.x / 100.0;
        let feather_norm = params.l_vig_b.z / 100.0;
        let outer_edge = min(1.0, inner_edge + feather_norm);
        // Corrected vignette semantics (was inverted): 0 at center, 1 at the
        // outer edge — positive Amount darkens the frame edges.
        var vig = smoothstep(inner_edge, outer_edge, dist);
        if (params.l_vig_a.z > 0.5) {
            vig = 1.0 - vig;
        }
        let norm_amt = params.l_vig_a.w / 100.0;
        if (norm_amt > 0.0) {
            rgb = rgb * (1.0 - vig * norm_amt);
        } else {
            rgb = rgb + (vec3<f32>(1.0) - rgb) * vig * abs(norm_amt);
        }
    }

    return emit_byte(clamp(rgb, vec3(0.0), vec3(1.0)), c.a);
"
            }
            "asc-cdl" => {
                r"
     let c = sample_byte(input.uv);
     let slope_r = params.p0; let slope_g = params.p1; let slope_b = params.p2;
     let offset_r = params.p3; let offset_g = params.p4; let offset_b = params.p5;
     let power_r = params.p6; let power_g = params.p7; let power_b = params.p8;
     let saturation = params.p9;
     let r = pow(max(slope_r * c.r + offset_r, 0.0), power_r);
     let g = pow(max(slope_g * c.g + offset_g, 0.0), power_g);
     let b = pow(max(slope_b * c.b + offset_b, 0.0), power_b);
     let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
     return emit_byte(clamp(mix(vec3(gray), vec3(r, g, b), saturation), vec3(0.0), vec3(1.0)), c.a);
 "
            }
            "brightness-contrast" => {
                r"
     let c = sample_byte(input.uv);
     let brightness = params.p0;
     let contrast = params.p1;
     let brightened = clamp(c.rgb * brightness, vec3(0.0), vec3(1.0));
     // contrast is a canonical FACTOR (1.0 = identity) — apply the CSS
     // contrast(N) formula directly: gain N around pivot 0.5. This matches
     // the CPU apply_contrast chain (effective gain N) and the browser
     // preview filter contrast(N).
     let contrasted = contrast * (brightened - 0.5) + 0.5;
     return emit_byte(clamp(contrasted, vec3(0.0), vec3(1.0)), c.a);
 "
            }
            "levels" => {
                r"
     let c = sample_byte(input.uv);
     let input_black = params.p0 / 255.0;
     let input_white = params.p1 / 255.0;
     let gamma = params.p2;
     let output_black = params.p3 / 255.0;
     let output_white = params.p4 / 255.0;
     let range = max(input_white - input_black, 0.0001);
     let gamma_inv = 1.0 / max(gamma, 0.0001);
     // sample_byte already yields normalized byte-space (0..1); pow requires a
     // non-negative base (WGSL pow is undefined for x < 0).
     let r = clamp(pow(max((c.r - input_black) / range, 0.0), gamma_inv) * (output_white - output_black) + output_black, 0.0, 1.0);
     let g = clamp(pow(max((c.g - input_black) / range, 0.0), gamma_inv) * (output_white - output_black) + output_black, 0.0, 1.0);
     let b = clamp(pow(max((c.b - input_black) / range, 0.0), gamma_inv) * (output_white - output_black) + output_black, 0.0, 1.0);
     return emit_byte(vec3(r, g, b), c.a);
 "
            }
            "procamp" => {
                r"
     let c = sample_byte(input.uv);
     let brightness = params.p0;
     let contrast = params.p1;
     let saturation = params.p2;
     let hue = params.p3 * 3.14159265 / 180.0;
     let brightened = clamp(c.rgb * brightness, vec3(0.0), vec3(1.0));
     // Canonical contrast factor (1.0 = identity) applied with the CSS
     // contrast(N) formula — matches the CPU chain and the preview filter.
     let contrasted = contrast * (brightened - 0.5) + 0.5;
     let gray = 0.2126 * contrasted.r + 0.7152 * contrasted.g + 0.0722 * contrasted.b;
     let saturated = gray + saturation * (contrasted - gray);
     let cos_h = cos(hue);
     let sin_h = sin(hue);
     let hue_mat = mat3x3(
         0.213 + cos_h * 0.787 - sin_h * 0.213,
         0.715 - cos_h * 0.715 - sin_h * 0.715,
         0.072 - cos_h * 0.072 + sin_h * 0.928,
         0.213 - cos_h * 0.213 + sin_h * 0.143,
         0.715 + cos_h * 0.285 + sin_h * 0.140,
         0.072 - cos_h * 0.072 - sin_h * 0.283,
         0.213 - cos_h * 0.213 - sin_h * 0.787,
         0.715 - cos_h * 0.715 + sin_h * 0.715,
         0.072 + cos_h * 0.928 + sin_h * 0.072,
     );
     let rotated = saturated * hue_mat;
     return emit_byte(clamp(rotated, vec3(0.0), vec3(1.0)), c.a);
 "
            }
            "posterize" => {
                r"
     let c = sample_byte(input.uv);
     let levels = max(params.p0, 2.0);
     let step = 255.0 / (levels - 1.0);
     let r = floor(c.r / step + 0.5) * step;
     let g = floor(c.g / step + 0.5) * step;
     let b = floor(c.b / step + 0.5) * step;
     return emit_byte(vec3(r, g, b), c.a);
 "
            }
            "video-limiter" => {
                r"
     let c = sample_byte(input.uv);
     let max_luma = clamp(params.p0 / 100.0, 0.0, 1.09);
     let min_luma = clamp(params.p1 / 100.0, -0.07, 0.075);
     let lum = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
     let target_lum = clamp(lum, min_luma * 255.0, max_luma * 255.0);
     let scale = select(1.0, target_lum / max(lum, 0.001), lum > 0.0);
     return emit_byte(clamp(c.rgb * scale, vec3(0.0), vec3(1.0)), c.a);
 "
            }
            "lighting-effects" => {
                r"
    // Typed lighting shared with the preview WebGL path (identical formulas):
    // gain(uv) = clamp(ambient + intensity * 0.7 * falloff, floor) per channel,
    // tinted by the light color. Type 0 = spot (radial falloff from center),
    // 1 = directional (uniform), 2 = omni (soft radial glow).
    let c = sample_byte(input.uv);
    let intensity = params.p0;
    let ambient = params.p1;
    let light_type = params.p2;
    let light_rgb = vec3(params.p3, params.p4, params.p5) / 255.0;
    let d = length(input.uv - vec2(0.5, 0.5)) * 1.41421356;
    var falloff = 1.0;
    if (light_type < 0.5) {
        falloff = 1.0 - smoothstep(0.25, 0.85, d);
    } else if (light_type > 1.5) {
        falloff = exp(-d * d * 4.0);
    }
    var gain = vec3<f32>(ambient) + intensity * 0.7 * falloff * light_rgb;
    gain = max(gain, vec3<f32>(0.05));
    return emit_byte(clamp(c.rgb * gain, vec3(0.0), vec3(1.0)), c.a);
"
            }
            "glow" => {
                r"
     let c = sample_byte(input.uv);
     let amount = params.p0;
     let radius = params.p1;
     let tex_size = vec2<f32>(textureDimensions(input_texture));
     let offset = radius * 0.5 / tex_size;
     var sum = vec4(0.0);
     var weight = 0.0;
     for (var dx = -2.0; dx <= 2.0; dx += 1.0) {
         for (var dy = -2.0; dy <= 2.0; dy += 1.0) {
             let w = 1.0 - abs(dx) * 0.2 - abs(dy) * 0.2;
             let uv2 = input.uv + vec2(dx * offset.x, dy * offset.y);
             sum += sample_byte(uv2) * w;
             weight += w;
         }
     }
     let glow = sum.rgb / weight;
     let result = c.rgb + glow * amount * 0.5;
     return emit_byte(clamp(result, vec3(0.0), vec3(1.0)), c.a);
 "
            }
            "camera-blur" => {
                r"
    // Ported 1:1 from the preview's applyCameraBlur: radial disc blur from
    // center with linear falloff, radius = blurPercent * 0.1. True-PSF kernel:
    // the 13x13 tap lattice is spaced radius/6 texels apart so it tiles the
    // disc contiguously (the old lattice spaced taps `radius` texels apart
    // while weighting by tap index -> net/grid artifact at full resolution);
    // weights come from the ACTUAL texel distance.
    let tex_size = vec2<f32>(textureDimensions(input_texture));
    let texel = 1.0 / tex_size;
    let radius = params.p0 * 0.1;
    if (radius < 0.001) {
        let c0 = sample_byte(input.uv);
        return emit_byte(c0.rgb, c0.a);
    }
    let spacing = radius / 6.0;
    // Alpha averages too: text/overlay textures carry their edges in alpha.
    var sum = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var total = 0.0;
    for (var y = -6.0; y <= 6.0; y += 1.0) {
        for (var x = -6.0; x <= 6.0; x += 1.0) {
            let off = vec2<f32>(x, y) * spacing;
            let dist = length(off);
            if (dist > radius) { continue; }
            let w = 1.0 - dist / max(radius, 0.001);
            sum = sum + sample_byte(input.uv + off * texel) * w;
            total = total + w;
        }
    }
    let tw = max(total, 0.001);
    return emit_byte(sum.rgb / tw, sum.a / tw);
"
            }
            "directional-blur" => {
                r"
    // Ported 1:1 from the preview's applyDirectionalBlur: 41 samples spread
    // evenly across ±blurLength with linear weights; out-of-bounds samples
    // are SKIPPED (no edge stretch, no discrete ghost copies).
    let tex_size = vec2<f32>(textureDimensions(input_texture));
    let texel = 1.0 / tex_size;
    let angle = params.p0 * 3.14159265 / 180.0;
    let blur_length = params.p1;
    if (blur_length < 0.001) {
        let c0 = sample_byte(input.uv);
        return emit_byte(c0.rgb, c0.a);
    }
    let dir = vec2<f32>(cos(angle), sin(angle));
    let num_samples = 20.0;
    let step_pixels = blur_length / num_samples;
    var sum = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var total_weight = 0.0;
    for (var i = -20.0; i <= 20.0; i += 1.0) {
        if (i < -num_samples || i > num_samples) { continue; }
        let sample_offset = i * step_pixels;
        let sample_uv = input.uv + dir * sample_offset * texel;
        if (sample_uv.x < 0.0 || sample_uv.x > 1.0 || sample_uv.y < 0.0 || sample_uv.y > 1.0) { continue; }
        let w = 1.0 - abs(i) / (num_samples + 1.0);
        // Alpha averages too: text/overlay textures carry their edges in alpha.
        sum = sum + sample_byte(sample_uv) * w;
        total_weight = total_weight + w;
    }
    if (total_weight < 0.001) {
        let c0 = sample_byte(input.uv);
        return emit_byte(c0.rgb, c0.a);
    }
    return emit_byte(sum.rgb / total_weight, sum.a / total_weight);
"
            }
            "unsharp-mask" => {
                r"
    // Ported 1:1 from the preview's applyUnsharpMask: Gaussian edge-extract
    // (sigma = radius, 1-texel taps), threshold compared against the
    // MAX-channel difference normalized to 0..1, amount scale 0..5.
    let tex_size = vec2<f32>(textureDimensions(input_texture));
    let texel = 1.0 / tex_size;
    let original = sample_byte(input.uv);
    let sigma = max(0.1, params.p1);
    let kernel_size = clamp(ceil(sigma * 3.0), 1.0, 16.0);
    var blurred = vec3<f32>(0.0, 0.0, 0.0);
    var total_weight = 0.0;
    for (var y = -16.0; y <= 16.0; y += 1.0) {
        for (var x = -16.0; x <= 16.0; x += 1.0) {
            if (x > kernel_size || -x > kernel_size || y > kernel_size || -y > kernel_size) { continue; }
            let dist2 = x * x + y * y;
            let w = exp(-dist2 / (2.0 * sigma * sigma));
            let s = sample_byte(input.uv + vec2<f32>(x, y) * texel);
            blurred = blurred + s.rgb * w;
            total_weight = total_weight + w;
        }
    }
    blurred = blurred / max(total_weight, 0.001);
    let edge_mask = original.rgb - blurred;
    let threshold_norm = params.p2 / 255.0;
    let abs_diff = abs(edge_mask);
    let max_diff = max(abs_diff.r, max(abs_diff.g, abs_diff.b));
    let threshold_mask = select(0.0, 1.0, threshold_norm <= max_diff);
    let amount_scale = params.p0;
    let sharpened = original.rgb + edge_mask * amount_scale * threshold_mask;
    return emit_byte(clamp(sharpened, vec3(0.0), vec3(1.0)), original.a);
"
            }
            "reduce-interlace-flicker" => {
                r"
     let c = sample_byte(input.uv);
     let softness = params.p0;
     let tex_size = vec2<f32>(textureDimensions(input_texture));
     let offset = softness * 0.5 / tex_size;
     var sum = vec4(0.0);
     var weight = 0.0;
     for (var dx = -2.0; dx <= 2.0; dx += 1.0) {
         for (var dy = -2.0; dy <= 2.0; dy += 1.0) {
             let w = 1.0 - abs(dx) * 0.2 - abs(dy) * 0.2;
             let uv2 = input.uv + vec2(dx * offset.x, dy * offset.y);
             sum += sample_byte(uv2) * w;
             weight += w;
         }
     }
     let blurred = sum.rgb / weight;
     let result = c.rgb * 0.7 + blurred * 0.3;
     return emit_byte(clamp(result, vec3(0.0), vec3(1.0)), c.a);
 "
            }
            // â”€â”€ CSS-FX family (distort + FilmImpact looks) â”€â”€
            // One generic body reproducing the browser's CSS buildFilter
            // semantics; per-kind differences live entirely in the packed
            // params. Stage order matches the CPU apply_css_fx chain:
            // geometry â†’ corner alpha â†’ mosaic â†’ blur â†’ color â†’ vignette â†’
            // ring â†’ opacity.
            "lens-distortion"
            | "magnify"
            | "mirror"
            | "offset"
            | "spherize"
            | "turbulent-displace"
            | "twirl"
            | "wave-warp"
            | "fi-camera-shake-fx"
            | "fi-alpha-fx"
            | "fi-blur-fx"
            | "fi-vignette-fx"
            | "fi-mosaic-fx"
            | "fi-rounded-crop-fx"
            | "fi-stroke-fx"
            | "fi-long-shadow-fx"
            | "fi-echo-glow-fx"
            | "fi-edge-glow-fx"
            | "fi-rgb-split-fx"
            | "fi-bokeh-blur-fx"
            | "fi-focus-blur-fx"
            | "fi-glint-fx"
            | "fi-light-leaks-fx"
            | "fi-volumetric-rays-fx"
            | "fi-wonder-glow-fx" => {
                r"
    let tex = vec2<f32>(textureDimensions(input_texture));
    var uv = input.uv;
    let needs_geom = (params.p1 != 1.0) || (params.p2 > 0.5) || (params.p3 != 0.0) || (params.p4 != 0.0) || (params.p5 != 0.0);
    if (needs_geom) {
        let ox = (input.uv.x - 0.5) * tex.x - params.p3;
        let oy = (input.uv.y - 0.5) * tex.y - params.p4;
        let rad = params.p5 * 3.14159265 / 180.0;
        let cr = cos(rad);
        let sr = sin(rad);
        let rx = ox * cr + oy * sr;
        let ry = -ox * sr + oy * cr;
        var sxx = params.p1;
        if (params.p2 > 0.5) { sxx = -sxx; }
        if (abs(sxx) < 1e-6) { sxx = select(-1e-6, 1e-6, sxx >= 0.0); }
        var syy = params.p1;
        if (abs(syy) < 1e-6) { syy = 1e-6; }
        uv = vec2<f32>(rx / sxx / tex.x, ry / syy / tex.y) + vec2<f32>(0.5, 0.5);
    }
    // Mosaic: quantize the SOURCE coordinates to block centers (nearest).
    if (params.p10 >= 2.0) {
        let bpx = max(params.p10, 2.0);
        let pxs = uv * tex;
        let bx = (floor(pxs.x / bpx) * bpx + bpx * 0.5) / tex.x;
        let by = (floor(pxs.y / bpx) * bpx + bpx * 0.5) / tex.y;
        uv = vec2<f32>(bx, by);
    }
    var c = sample_byte(uv);
    var c_rgb = c.rgb;
    var c_a = c.a;
    // Corner-radius alpha (CSS borderRadius + overflow hidden), output space.
    if (params.p11 > 0.001) {
        let rxn = params.p11 / 100.0;
        let rx = rxn * tex.x;
        let ry = rxn * tex.y;
        let opx = input.uv.x * tex.x;
        let opy = input.uv.y * tex.y;
        var dx = 0.0;
        if (opx < rx) { dx = rx - opx; }
        if (opx > tex.x - rx) { dx = opx - (tex.x - rx); }
        var dy = 0.0;
        if (opy < ry) { dy = ry - opy; }
        if (opy > tex.y - ry) { dy = opy - (tex.y - ry); }
        if (dx > 0.0 && dy > 0.0) {
            let nx = dx / rx;
            let ny = dy / ry;
            if (nx * nx + ny * ny > 1.0) { c_a = 0.0; }
        }
    }
    // Blur: 5x5 box average in byte space around the mapped source coords.
    if (params.p6 > 0.01) {
        let off = params.p6 / vec2<f32>(tex);
        var sum = vec3<f32>(0.0, 0.0, 0.0);
        var asum = 0.0;
        var wsum = 0.0;
        for (var dyb = -2.0; dyb <= 2.0; dyb += 1.0) {
            for (var dxb = -2.0; dxb <= 2.0; dxb += 1.0) {
                let s = sample_byte(uv + vec2<f32>(dxb * off.x, dyb * off.y));
                sum = sum + s.rgb;
                asum = asum + s.a;
                wsum = wsum + 1.0;
            }
        }
        c_rgb = sum / wsum;
        c_a = asum / wsum;
    }
    // Color chain.
    if (params.p7 != 1.0) { c_rgb = clamp(c_rgb * params.p7, vec3<f32>(0.0), vec3<f32>(1.0)); }
    if (params.p8 != 0.0) {
        let gray = dot(c_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        c_rgb = clamp(gray + (1.0 + params.p8) * (c_rgb - gray), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (params.p9 != 0.0) {
        let ang = params.p9 * 3.14159265 / 180.0;
        let ch = cos(ang);
        let sh = sin(ang);
        let m = mat3x3<f32>(
            0.213 + ch * 0.787 - sh * 0.213, 0.715 - ch * 0.715 - sh * 0.715, 0.072 - ch * 0.072 + sh * 0.928,
            0.213 - ch * 0.213 + sh * 0.143, 0.715 + ch * 0.285 + sh * 0.140, 0.072 - ch * 0.072 - sh * 0.283,
            0.213 - ch * 0.213 - sh * 0.787, 0.715 - ch * 0.715 + sh * 0.715, 0.072 + ch * 0.928 + sh * 0.072,
        );
        c_rgb = clamp(c_rgb * m, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    // Vignette (inset box-shadow approximation).
    if (params.p12 > 0.001) {
        let dxn = abs(input.uv.x - 0.5) * 2.0;
        let dyn = abs(input.uv.y - 0.5) * 2.0;
        let d = length(vec2<f32>(dxn, dyn)) / 1.41421356;
        let t = clamp((d - params.p13) / max(1.0 - params.p13, 0.001), 0.0, 1.0);
        c_rgb = c_rgb * (1.0 - params.p12 * t);
    }
    // Inner ring band (outline with negative offset).
    if (params.p14 > 0.5) {
        let dist = min(min(input.uv.x * tex.x, (1.0 - input.uv.x) * tex.x),
                       min(input.uv.y * tex.y, (1.0 - input.uv.y) * tex.y));
        if (dist < params.p14) {
            c_rgb = vec3<f32>(params.p16 / 255.0, params.p17 / 255.0, params.p18 / 255.0);
            c_a = 1.0;
        }
    }
    // Output opacity.
    if (params.p0 < 1.0) { c_a = c_a * params.p0; }
    return emit_byte(clamp(c_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c_a);
"
            }
            other_kind => {
                bail!("[GPU] Unsupported effect '{}'. Preflight bug.", other_kind)
            }
        };

        // Lumetri Phase B helper functions — emitted ONLY for the lumetri arm
        // (other kinds share the same uniform struct but never call these).
        let lumetri_helpers = if effect.kind == "lumetri-color" {
            r"
// ── Lumetri Phase B helpers (port of gpu-video-wrapper.tsx per-clip math) ──

fn lc_hue2rgb(tIn: f32, p: f32, q: f32) -> f32 {
    var t = tIn;
    if (t < 0.0) { t = t + 1.0; }
    if (t > 1.0) { t = t - 1.0; }
    if (t < 1.0 / 6.0) { return p + (q - p) * 6.0 * t; }
    if (t < 1.0 / 2.0) { return q; }
    if (t < 2.0 / 3.0) { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
    return p;
}

fn lc_hsl2rgb(c: vec3<f32>) -> vec3<f32> {
    if (c.y == 0.0) { return vec3<f32>(c.z); }
    let q = select(c.z + c.y - c.z * c.y, c.z * (1.0 + c.y), c.z < 0.5);
    let p = 2.0 * c.z - q;
    return vec3<f32>(
        lc_hue2rgb(c.x + 1.0 / 3.0, p, q),
        lc_hue2rgb(c.x, p, q),
        lc_hue2rgb(c.x - 1.0 / 3.0, p, q),
    );
}

fn lc_rgb2hsl(cIn: vec3<f32>) -> vec3<f32> {
    let c = clamp(cIn, vec3<f32>(0.0), vec3<f32>(1.0));
    let maxC = max(max(c.r, c.g), c.b);
    let minC = min(min(c.r, c.g), c.b);
    let l = (maxC + minC) / 2.0;
    var h = 0.0;
    var s = 0.0;
    if (maxC != minC) {
        let d = maxC - minC;
        let denom = select(maxC + minC, 2.0 - maxC - minC, l > 0.5);
        s = d / max(denom, 0.00001);
        if (maxC == c.r) {
            h = (c.g - c.b) / d + select(0.0, 6.0, c.g < c.b);
        } else if (maxC == c.g) {
            h = (c.b - c.r) / d + 2.0;
        } else {
            h = (c.r - c.g) / d + 4.0;
        }
        h = h / 6.0;
    }
    return vec3<f32>(h, s, l);
}

// TRUE per-channel RGB curve: piecewise-linear through up to 8 sorted
// control points (normalized 0..1), clamped at the ends. count 0 = identity.
// Each vec4 holds two points: (x0, y0, x1, y1).
fn lc_rgb_curve(c0: vec4<f32>, c1: vec4<f32>, c2: vec4<f32>, c3: vec4<f32>, count: f32, x: f32) -> f32 {
    // Anchored at (0,0) and (1,1) — a point on the diagonal keeps the curve diagonal.
    if (count < 0.5) { return x; }
    var px = array<f32, 8>(c0.x, c0.z, c1.x, c1.z, c2.x, c2.z, c3.x, c3.z);
    var py = array<f32, 8>(c0.y, c0.w, c1.y, c1.w, c2.y, c2.w, c3.y, c3.w);
    let n = i32(count);
    var ex = array<f32, 10>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    var ey = array<f32, 10>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    ex[0]=0.0; ey[0]=0.0;
    for (var k: i32 = 0; k < 8; k++) { if (k < n) { ex[k+1]=px[k]; ey[k+1]=py[k]; } }
    ex[n+1]=1.0; ey[n+1]=1.0;
    let m = n + 2;
    let xc = clamp(x, 0.0, 1.0);
    for (var i: i32 = 0; i < 9; i++) {
        if (i >= m - 1) { break; }
        if (xc >= ex[i] && xc <= ex[i+1]) {
            let dx = ex[i+1] - ex[i];
            var t = select(0.0, (xc - ex[i]) / dx, dx > 1e-6);
            return mix(ey[i], ey[i+1], t);
        }
    }
    return clamp(x, 0.0, 1.0);
}

// Hue/sat curve: linear (non-circular) interpolation — port of the preview's
// interpolateLinearCurve. Each vec4 holds two points in 0..255 UI space.
fn lc_hs_linear(v0: vec4<f32>, v1: vec4<f32>, v2: vec4<f32>, v3: vec4<f32>, v4: vec4<f32>, count: f32, inputX: f32) -> f32 {
    if (count < 0.5) { return 128.0; }
    var px = array<f32, 10>(v0.x, v0.z, v1.x, v1.z, v2.x, v2.z, v3.x, v3.z, v4.x, v4.z);
    var py = array<f32, 10>(v0.y, v0.w, v1.y, v1.w, v2.y, v2.w, v3.y, v3.w, v4.y, v4.w);
    let n = i32(count);
    if (n == 1) {
        if (inputX < px[0]) {
            return mix(128.0, py[0], inputX / (px[0] + 0.001));
        }
        return mix(py[0], 128.0, (inputX - px[0]) / (255.0 - px[0] + 0.001));
    }
    var i = 0;
    loop {
        if (i >= n - 1) { break; }
        if (inputX >= px[i] && inputX <= px[i + 1]) {
            let denom = max(abs(px[i + 1] - px[i]), 0.001);
            let t = (inputX - px[i]) / denom;
            return mix(py[i], py[i + 1], clamp(t, 0.0, 1.0));
        }
        i = i + 1;
    }
    if (inputX < px[0]) { return 128.0; }
    if (inputX > px[n - 1]) { return 128.0; }
    return clamp(py[n - 1], 0.0, 255.0);
}

// Hue/sat curve: circular (hue wraparound) interpolation — port of the
// preview's interpolateHueCurveFixed.
fn lc_hs_hue(v0: vec4<f32>, v1: vec4<f32>, v2: vec4<f32>, v3: vec4<f32>, v4: vec4<f32>, count: f32, inputX: f32) -> f32 {
    if (count < 0.5) { return 128.0; }
    var px = array<f32, 10>(v0.x, v0.z, v1.x, v1.z, v2.x, v2.z, v3.x, v3.z, v4.x, v4.z);
    var py = array<f32, 10>(v0.y, v0.w, v1.y, v1.w, v2.y, v2.w, v3.y, v3.w, v4.y, v4.w);
    let n = i32(count);
    if (n == 1) { return py[0]; }
    var i = 0;
    loop {
        if (i >= n - 1) { break; }
        let wrap = (px[i + 1] < px[i]) || (abs(px[i + 1] - px[i]) > 200.0);
        if (wrap) {
            if (inputX >= px[i] || inputX <= px[i + 1]) {
                let span = 255.0 - px[i] + px[i + 1] + 0.001;
                let t = select((inputX + 255.0 - px[i]) / span, (inputX - px[i]) / span, inputX >= px[i]);
                return mix(py[i], py[i + 1], t);
            }
        } else if (inputX >= px[i] && inputX <= px[i + 1]) {
            return mix(py[i], py[i + 1], (inputX - px[i]) / (px[i + 1] - px[i] + 0.001));
        }
        i = i + 1;
    }
    // Edge blend toward the first/last point near the hue wraparound
    // (preview's 0-10 / 245-255 fixups; unused slots default to neutral 128).
    if (inputX < 10.0) {
        let t = (inputX + 10.0) / 10.0;
        return mix(py[9], py[0], t);
    }
    if (inputX > 245.0) {
        let t = (inputX - 245.0) / 10.0;
        return mix(py[9], py[0], t);
    }
    return clamp(py[n - 1], 0.0, 255.0);
}

// Gaussian hue-selective weight (circular distance, sigma 25) — port of the
// preview's computeGaussianHueWeight.
fn lc_hue_weight(v0: vec4<f32>, v1: vec4<f32>, v2: vec4<f32>, v3: vec4<f32>, v4: vec4<f32>, count: f32, pixelHue: f32) -> f32 {
    if (count < 0.5) { return 0.0; }
    var px = array<f32, 10>(v0.x, v0.z, v1.x, v1.z, v2.x, v2.z, v3.x, v3.z, v4.x, v4.z);
    var maxW = 0.0;
    let twoSigmaSq = 2.0 * 25.0 * 25.0;
    var i = 0;
    loop {
        if (i >= 10) { break; }
        if (f32(i) < count) {
            var d = abs(pixelHue - px[i]);
            d = min(d, 255.0 - d);
            maxW = max(maxW, exp(-(d * d) / twoSigmaSq));
        }
        i = i + 1;
    }
    return maxW;
}

// HSL key mask at an arbitrary uv — port of the preview's gHSLKeyMask:
// boundary-feathered hue/sat/luma windows (feather = a percentage of the
// range width, floor 0.005 in fraction space), hue wraps. Selector ranges
// arrive in UI units (hue 0..360, sat/luma 0..100) and are normalized here,
// exactly like the preview shader.
//
// `feather` is the canonical `hslSecondary.refine.feather` control as a
// FRACTION (0..1). It was hard-coded to 0.02 here, in the CPU renderer and
// in the browser GLSL, so the slider the panel exposes did nothing on the
// native path. The default of 0.02 reproduces the retired behaviour exactly.
fn lc_hsl_key_mask(uv: vec2<f32>, hueMin: f32, hueMax: f32, satMin: f32, satMax: f32, lumMin: f32, lumMax: f32, feather: f32) -> f32 {
    let px = sample_byte(uv).rgb;
    let recLuma = dot(px, vec3<f32>(0.2126, 0.7152, 0.0722));
    let hsl = lc_rgb2hsl(px);
    let pixH = hsl.x;
    let pixS = hsl.y;

    let hMn = hueMin / 360.0;
    let hMx = hueMax / 360.0;
    let sMn = satMin / 100.0;
    let sMx = satMax / 100.0;
    let lMn = lumMin / 100.0;
    let lMx = lumMax / 100.0;

    // Hue window with wraparound support.
    let hWidth = hMx - hMn;
    let hFeather = max(0.005, hWidth * feather);
    var hueMask: f32;
    if (hMn > hMx) {
        // Wrapped range (e.g. 300..60): inside = pH >= min OR pH <= max.
        hueMask = max(
            smoothstep(hMn - hFeather, hMn, pixH),
            1.0 - smoothstep(hMx, hMx + hFeather, pixH),
        );
    } else {
        hueMask = smoothstep(hMn - hFeather, hMn, pixH) *
                  (1.0 - smoothstep(hMx, hMx + hFeather, pixH));
    }
    // Saturation window (0..1).
    let sWidth = sMx - sMn;
    let sFeather = max(0.005, sWidth * feather);
    let satMask = smoothstep(sMn - sFeather, sMn, pixS) *
                  (1.0 - smoothstep(sMx, sMx + sFeather, pixS));
    // Luma window uses Rec.709 luma (0..1).
    let lWidth = lMx - lMn;
    let lFeather = max(0.005, lWidth * feather);
    let lumMask = smoothstep(lMn - lFeather, lMn, recLuma) *
                  (1.0 - smoothstep(lMx, lMx + lFeather, recLuma));
    return hueMask * satMask * lumMask;
}

// Box-blur the key mask over a (2r+1)^2 neighborhood — port of the preview's
// gHSLCleanedMask (denoise + refine blur).
fn lc_hsl_cleaned_mask(uv: vec2<f32>, radius: f32, hueMin: f32, hueMax: f32, satMin: f32, satMax: f32, lumMin: f32, lumMax: f32, feather: f32) -> f32 {
    if (radius < 0.5) {
        return lc_hsl_key_mask(uv, hueMin, hueMax, satMin, satMax, lumMin, lumMax, feather);
    }
    let tex_size = vec2<f32>(textureDimensions(input_texture));
    let px = 1.0 / tex_size;
    let r = i32(min(radius, 25.0));
    var sum = 0.0;
    var count = 0.0;
    for (var dy = -r; dy <= r; dy = dy + 1) {
        for (var dx = -r; dx <= r; dx = dx + 1) {
            let nuv = uv + vec2<f32>(f32(dx), f32(dy)) * px;
            let cuv = clamp(nuv, vec2<f32>(0.0), vec2<f32>(1.0));
            sum = sum + lc_hsl_key_mask(cuv, hueMin, hueMax, satMin, satMax, lumMin, lumMax, feather);
            count = count + 1.0;
        }
    }
    return select(lc_hsl_key_mask(uv, hueMin, hueMax, satMin, satMax, lumMin, lumMax, feather), sum / count, count > 0.0);
}
"
        } else {
            ""
        };

        // Helpers must be declared BEFORE the `@fragment fn` (WGSL has no
        // nested functions) — inject at the header's `@fragment` marker.
        let header = if effect.kind == "lumetri-color" {
            header.replacen("@fragment", &format!("{}\n@fragment", lumetri_helpers), 1)
        } else {
            header.to_string()
        };

        Ok(header + body + "\n}")
    }

    fn build_effect_params(&self, effect: &EffectOp) -> Vec<u8> {
        // 248 floats = 992 bytes, matching the WGSL EffectParams struct
        // (p0..p19 scalars + the Lumetri Phase B vec4 block). Kinds that use
        // fewer floats zero-fill the rest.
        let mut params = vec![0.0f32; 248];
        let p = &effect.params;
        match effect.kind.as_str() {
            "brightness" => {
                params[0] = p.brightness;
            }
            "contrast" => {
                params[0] = p.contrast;
            }
            "saturate" | "saturation" => {
                params[0] = p.saturation;
            }
            "hue-rotate" => {
                params[0] = p.hue_rotate_deg;
            }
            "sepia" => {
                params[0] = p.sepia;
            }
            "grayscale" => {
                params[0] = p.grayscale;
            }
            "invert" => {
                params[0] = p.invert;
            }
            "tint" => {
                // Duotone endpoints normalized to 0..1 for the shader.
                params[0] = p.tint_black[0] / 255.0;
                params[1] = p.tint_black[1] / 255.0;
                params[2] = p.tint_black[2] / 255.0;
                params[3] = p.tint_white[0] / 255.0;
                params[4] = p.tint_white[1] / 255.0;
                params[5] = p.tint_white[2] / 255.0;
                params[6] = p.tint_amount;
            }
            "blur" | "gaussian-blur" => {
                params[0] = p.blur_radius;
                params[1] = p.gaussian_dimensions;
                params[2] = if p.gaussian_repeat_edge { 1.0 } else { 0.0 };
            }
            "sharpen" => {
                params[0] = p.sharpen;
            }
            "color-balance" => {
                params[0] = p.shadows[0];
                params[1] = p.shadows[1];
                params[2] = p.shadows[2];
                params[3] = p.midtones[0];
                params[4] = p.midtones[1];
                params[5] = p.midtones[2];
                params[6] = p.highlights[0];
                params[7] = p.highlights[1];
                params[8] = p.highlights[2];
            }
            "extract" => {
                params[0] = p.extract_black;
                params[1] = p.extract_white;
                params[2] = p.extract_softness;
                params[3] = if p.extract_invert { 1.0 } else { 0.0 };
            }
            "lumetri-color" => {
                for i in 0..7 {
                    params[i] = p.lumetri[i];
                }
                params[7] = p.lumetri_temperature;
                params[8] = p.lumetri_tint;

                // ── Phase B (flat indices mirror the WGSL vec4 layout) ──
                params[20] = p.lumetri_wheel_shadows[0];
                params[21] = p.lumetri_wheel_shadows[1];
                params[22] = p.lumetri_wheel_shadows[2];
                params[24] = p.lumetri_wheel_midtones[0];
                params[25] = p.lumetri_wheel_midtones[1];
                params[26] = p.lumetri_wheel_midtones[2];
                params[28] = p.lumetri_wheel_highlights[0];
                params[29] = p.lumetri_wheel_highlights[1];
                params[30] = p.lumetri_wheel_highlights[2];
                params[32] = p.lumetri_creative_saturation;
                params[33] = p.lumetri_vibrance;
                params[34] = p.lumetri_faded_film;
                params[35] = p.lumetri_sharpen;
                params[36] = p.lumetri_shadow_tint[0];
                params[37] = p.lumetri_shadow_tint[1];
                params[38] = p.lumetri_shadow_tint[2];
                params[40] = p.lumetri_highlight_tint[0];
                params[41] = p.lumetri_highlight_tint[1];
                params[42] = p.lumetri_highlight_tint[2];
                params[44] = p.lumetri_tint_balance;
                params[45] = if p.lumetri_vignette_enabled { 1.0 } else { 0.0 };
                params[46] = if p.lumetri_vignette_invert { 1.0 } else { 0.0 };
                params[47] = p.lumetri_vignette_amount;
                params[48] = p.lumetri_vignette_midpoint;
                params[49] = p.lumetri_vignette_roundness;
                params[50] = p.lumetri_vignette_feather;
                params[51] = if p.lumetri_hsl_enabled { 1.0 } else { 0.0 };
                params[52] = if p.lumetri_hsl_invert { 1.0 } else { 0.0 };
                params[53] = p.lumetri_hsl_sharpen;
                params[54] = p.lumetri_hsl_ranges[0];
                params[55] = p.lumetri_hsl_ranges[1];
                params[56] = p.lumetri_hsl_ranges[2];
                params[57] = p.lumetri_hsl_ranges[3];
                params[58] = p.lumetri_hsl_ranges[4];
                params[59] = p.lumetri_hsl_ranges[5];
                params[60] = p.lumetri_hsl_color[0];
                params[61] = p.lumetri_hsl_color[1];
                params[62] = p.lumetri_hsl_color[2];
                params[63] = p.lumetri_hsl_saturation;
                params[64] = p.lumetri_hsl_contrast;
                params[65] = p.lumetri_hsl_temperature;
                params[66] = p.lumetri_hsl_tint;
                params[67] = p.lumetri_hsl_denoise;
                params[68] = p.lumetri_hsl_blur;
                // The HSL key-mask feather as a FRACTION (0..1) — the canonical
                // hslSecondary.refine.feather control. It lives in the
                // l_hsl_d padding slot, so the uniform does not grow.
                params[69] = (p.lumetri_hsl_feather.clamp(0.0, 100.0) / 100.0) as f32;
                for i in 0..4 {
                    params[72 + i] = p.lumetri_rgb_curve_counts[i];
                }
                // RGB curve points: 4 channels × 8 points × (x, y), packed as
                // vec4 pairs (x0, y0, x1, y1) — matches l_rgb_pts[16].
                for i in 0..64 {
                    params[76 + i] = p.lumetri_rgb_curves[i];
                }
                params[140] = p.lumetri_hue_sat_counts[0];
                params[141] = p.lumetri_hue_sat_counts[1];
                params[142] = p.lumetri_hue_sat_counts[2];
                params[143] = p.lumetri_hue_sat_counts[3];
                params[144] = p.lumetri_hue_sat_counts[4];
                // Hue/sat points: 5 curves × 10 points × (x, y), vec4 pairs —
                // matches l_hs_pts[25].
                for i in 0..100 {
                    params[148 + i] = p.lumetri_hue_sat_curves[i];
                }
            }
            "asc-cdl" => {
                for i in 0..10 {
                    params[i] = p.asc_cdl[i];
                }
            }
            "brightness-contrast" => {
                params[0] = p.brightness;
                params[1] = p.contrast;
            }
            "levels" => {
                params[0] = p.levels_input_black;
                params[1] = p.levels_input_white;
                params[2] = p.levels_gamma;
                params[3] = p.levels_output_black;
                params[4] = p.levels_output_white;
            }
            "procamp" => {
                params[0] = p.procamp_brightness;
                params[1] = p.procamp_contrast;
                params[2] = p.procamp_saturation;
                params[3] = p.procamp_hue;
            }
            "posterize" => {
                params[0] = p.posterize_levels;
            }
            "video-limiter" => {
                params[0] = p.video_limiter_max_luma;
                params[1] = p.video_limiter_min_luma;
            }
            "lighting-effects" => {
                params[0] = p.lighting_intensity;
                params[1] = p.lighting_ambient;
                params[2] = p.lighting_light_type as f32;
                params[3] = p.lighting_light_color[0];
                params[4] = p.lighting_light_color[1];
                params[5] = p.lighting_light_color[2];
            }
            "glow" => {
                params[0] = p.glow_amount;
                params[1] = p.glow_radius;
            }
            "camera-blur" => {
                params[0] = p.camera_blur_percent;
            }
            "directional-blur" => {
                params[0] = p.directional_blur_angle;
                params[1] = p.directional_blur_length;
            }
            "unsharp-mask" => {
                params[0] = p.unsharp_amount;
                params[1] = p.unsharp_radius;
                params[2] = p.unsharp_threshold;
            }
            "reduce-interlace-flicker" => {
                params[0] = p.reduce_flicker_softness;
            }
            // â”€â”€ CSS-FX family: generic param packing â”€â”€
            // p0 opacity, p1 scale, p2 flip_x, p3/4 translate px, p5 rotate deg,
            // p6 blur px, p7 brightness, p8 saturation-1, p9 hue deg,
            // p10 mosaic px, p11 corner %, p12 vig amount, p13 vig mid,
            // p14 ring px, p15 spare, p16-18 ring RGB.
            "lens-distortion"
            | "magnify"
            | "mirror"
            | "offset"
            | "spherize"
            | "turbulent-displace"
            | "twirl"
            | "wave-warp"
            | "fi-camera-shake-fx"
            | "fi-alpha-fx"
            | "fi-blur-fx"
            | "fi-vignette-fx"
            | "fi-mosaic-fx"
            | "fi-rounded-crop-fx"
            | "fi-stroke-fx"
            | "fi-long-shadow-fx"
            | "fi-echo-glow-fx"
            | "fi-edge-glow-fx"
            | "fi-rgb-split-fx"
            | "fi-bokeh-blur-fx"
            | "fi-focus-blur-fx"
            | "fi-glint-fx"
            | "fi-light-leaks-fx"
            | "fi-volumetric-rays-fx"
            | "fi-wonder-glow-fx" => {
                params[0] = p.fx_opacity;
                params[1] = p.fx_scale;
                params[2] = if p.fx_flip_x { 1.0 } else { 0.0 };
                params[3] = p.fx_translate[0];
                params[4] = p.fx_translate[1];
                params[5] = p.fx_rotate_deg;
                params[6] = p.blur_radius.max(0.0);
                params[7] = p.brightness;
                params[8] = p.saturation - 1.0;
                params[9] = p.hue_rotate_deg;
                params[10] = p.fx_mosaic_block;
                params[11] = p.fx_corner_radius_pct;
                params[12] = p.fx_vignette_amount;
                params[13] = p.fx_vignette_mid;
                params[14] = p.fx_ring_size_px;
                params[16] = p.fx_ring_color[0];
                params[17] = p.fx_ring_color[1];
                params[18] = p.fx_ring_color[2];
            }
            _ => {}
        }
        bytemuck::cast_slice(&params[..]).to_vec()
    }

    fn create_dissolve_pipeline(&mut self, additive: bool) -> Result<()> {
        let label = if additive {
            "additive_dissolve"
        } else {
            "dissolve"
        };
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("{}_layout", label)),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let frag_source = if additive {
            shaders::ADDITIVE_DISSOLVE_FRAGMENT
        } else {
            shaders::DISSOLVE_FRAGMENT
        };
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, label, frag_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(label)?;
        let entry_point = if additive {
            "fs_additive_dissolve"
        } else {
            "fs_dissolve"
        };
        let pipe = self.build_fullscreen_pipeline(
            &format!("{}_pipeline", label),
            vert,
            frag,
            entry_point,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        if additive {
            self.additive_dissolve_pipeline = Some(pair);
        } else {
            self.dissolve_pipeline = Some(pair);
        }
        Ok(())
    }

    /// Standard blend bind-group layout: texture_a, texture_b, sampler, uniform.
    fn blend_layout(&self, label: &str) -> wgpu::BindGroupLayout {
        self.device
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(&format!("{}_layout", label)),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            })
    }

    fn create_non_additive_pipeline(&mut self) -> Result<()> {
        let label = "non_additive_dissolve";
        let layout = self.blend_layout(label);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            label,
            shaders::NON_ADDITIVE_DISSOLVE_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(label)?;
        let pipe = self.build_fullscreen_pipeline(
            &format!("{}_pipeline", label),
            vert,
            frag,
            "fs_non_additive",
            &layout,
        );
        self.non_additive_dissolve_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_film_dissolve_pipeline(&mut self) -> Result<()> {
        let label = "film_dissolve";
        let layout = self.blend_layout(label);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            label,
            shaders::FILM_DISSOLVE_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(label)?;
        let pipe = self.build_fullscreen_pipeline(
            &format!("{}_pipeline", label),
            vert,
            frag,
            "fs_film_dissolve",
            &layout,
        );
        self.film_dissolve_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_fi_mosaic_impact_pipeline(&mut self) -> Result<()> {
        let label = "fi_mosaic_impact";
        let layout = self.blend_layout(label);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            label,
            shaders::FI_MOSAIC_IMPACT_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(label)?;
        let pipe = self.build_fullscreen_pipeline(
            &format!("{}_pipeline", label),
            vert,
            frag,
            "fs_fi_mosaic_impact",
            &layout,
        );
        self.fi_mosaic_impact_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_push_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("push_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ =
            self.shaders
                .get_or_compile(&self.device.device, "push_frag", shaders::PUSH_FRAGMENT);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("push_frag")?;
        let pipe = self.build_fullscreen_pipeline("push_pipeline", vert, frag, "fs_push", &layout);
        self.push_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_slide_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("slide_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ =
            self.shaders
                .get_or_compile(&self.device.device, "slide_frag", shaders::SLIDE_FRAGMENT);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("slide_frag")?;
        let pipe =
            self.build_fullscreen_pipeline("slide_pipeline", vert, frag, "fs_slide", &layout);
        self.slide_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_wipe_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("wipe_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ =
            self.shaders
                .get_or_compile(&self.device.device, "wipe_frag", shaders::WIPE_FRAGMENT);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("wipe_frag")?;
        let pipe = self.build_fullscreen_pipeline("wipe_pipeline", vert, frag, "fs_wipe", &layout);
        self.wipe_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_iris_circle_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("iris_circle_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "iris_circle_frag",
            shaders::IRIS_CIRCLE_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("iris_circle_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "iris_circle_pipeline",
            vert,
            frag,
            "fs_iris_circle",
            &layout,
        );
        self.iris_circle_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_iris_box_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("iris_box_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "iris_box_frag",
            shaders::IRIS_BOX_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("iris_box_frag")?;
        let pipe =
            self.build_fullscreen_pipeline("iris_box_pipeline", vert, frag, "fs_iris_box", &layout);
        self.iris_box_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_clock_wipe_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("clock_wipe_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "clock_wipe_frag",
            shaders::CLOCK_WIPE_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("clock_wipe_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "clock_wipe_pipeline",
            vert,
            frag,
            "fs_clock_wipe",
            &layout,
        );
        self.clock_wipe_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_dip_to_black_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("dip_to_black_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "dip_to_black_frag",
            shaders::DIP_TO_BLACK_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("dip_to_black_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "dip_to_black_pipeline",
            vert,
            frag,
            "fs_dip_to_black",
            &layout,
        );
        self.dip_to_black_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_dip_to_white_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("dip_to_white_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "dip_to_white_frag",
            shaders::DIP_TO_WHITE_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("dip_to_white_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "dip_to_white_pipeline",
            vert,
            frag,
            "fs_dip_to_white",
            &layout,
        );
        self.dip_to_white_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_star_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("star_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ =
            self.shaders
                .get_or_compile(&self.device.device, "star_frag", shaders::STAR_FRAGMENT);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("star_frag")?;
        let pipe = self.build_fullscreen_pipeline("star_pipeline", vert, frag, "fs_star", &layout);
        self.star_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_page_peel_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("page_peel_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "page_peel_frag",
            shaders::PAGE_PEEL_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("page_peel_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "page_peel_pipeline",
            vert,
            frag,
            "fs_page_peel",
            &layout,
        );
        self.page_peel_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_page_turn_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("page_turn_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "page_turn_frag",
            shaders::PAGE_TURN_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("page_turn_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "page_turn_pipeline",
            vert,
            frag,
            "fs_page_turn",
            &layout,
        );
        self.page_turn_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_iris_diamond_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("iris_diamond_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "iris_diamond_frag",
            shaders::IRIS_DIAMOND_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("iris_diamond_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "iris_diamond_pipeline",
            vert,
            frag,
            "fs_iris_diamond",
            &layout,
        );
        self.iris_diamond_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_iris_cross_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("iris_cross_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "iris_cross_frag",
            shaders::IRIS_CROSS_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("iris_cross_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "iris_cross_pipeline",
            vert,
            frag,
            "fs_iris_cross",
            &layout,
        );
        self.iris_cross_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_mask_wipe_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("mask_wipe_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "mask_wipe_frag",
            shaders::MASK_WIPE_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("mask_wipe_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "mask_wipe_pipeline",
            vert,
            frag,
            "fs_mask_wipe",
            &layout,
        );
        self.mask_wipe_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_transform_core_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("transform_core_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "transform_core_frag",
            shaders::TRANSFORM_CORE_FRAGMENT,
        );
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("transform_core_frag")?;
        let pipe = self.build_fullscreen_pipeline(
            "transform_core_pipeline",
            vert,
            frag,
            "fs_transform_core",
            &layout,
        );
        self.transform_core_pipeline = Some(Arc::new((pipe, layout)));
        Ok(())
    }

    fn create_mask_pipeline(&mut self) -> Result<()> {
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("mask_layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: true },
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 4,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                    ],
                });
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ =
            self.shaders
                .get_or_compile(&self.device.device, "mask_frag", shaders::MASK_FRAGMENT);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader("mask_frag")?;
        let pipe = self.build_fullscreen_pipeline("mask_pipeline", vert, frag, "fs_mask", &layout);
        self.mask_pipeline = Some(Arc::new((pipe, layout)));
        // 1x1 black texture used as the initial (zero) running-coverage input so
        // the first mask pass sets coverage = vis (union accumulator starts at 0).
        let (zero_tex, _zero_view) = self.create_render_target(1, 1, "mask_zero");
        self.write_texture_aligned(&zero_tex, &[0u8, 0u8, 0u8, 0u8], 1, 1, "mask_zero");
        self.mask_zero = Some(Arc::new(zero_tex));
        Ok(())
    }

    fn create_blank_texture(&self, width: u32, height: u32) -> Result<Arc<wgpu::Texture>> {
        let w = width.max(1);
        let h = height.max(1);
        let (texture, _view) = self.create_render_target(w, h, "blank");
        let black = vec![0u8; (w * h * 4) as usize];
        self.write_texture_aligned(&texture, &black, w, h, "blank");
        Ok(Arc::new(texture))
    }

    fn readback_texture(
        &self,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
        frame_idx: u64,
    ) -> Result<Vec<u8>> {
        // Clamp readback dimensions to actual texture size to avoid GPU copy errors
        let tex_w = texture.size().width;
        let tex_h = texture.size().height;
        let readback_w = width.min(tex_w).max(1);
        let readback_h = height.min(tex_h).max(1);

        let row_pitch = readback_w * 4;

        // A REUSABLE slot from the bounded ring, instead of a fresh buffer
        // per readback. The slot is only released back AFTER the map has
        // resolved and the bytes have been copied out, so it can never be
        // reused before the GPU has finished with it.
        let (buffer, padded_row_pitch) =
            self.readback_ring
                .acquire(&self.device.device, readback_w, readback_h);

        let mut encoder = self
            .device
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("readback"),
            });

        encoder.copy_texture_to_buffer(
            wgpu::ImageCopyTexture {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::ImageCopyBuffer {
                buffer: &buffer,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row_pitch),
                    rows_per_image: Some(readback_h),
                },
            },
            wgpu::Extent3d {
                width: readback_w,
                height: readback_h,
                depth_or_array_layers: 1,
            },
        );

        self.device.queue.submit(Some(encoder.finish()));

        let buffer_slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            tx.send(result).ok();
        });

        // A BOUNDED POLL LOOP, not `poll(Maintain::Wait)`.
        //
        // `Maintain::Wait` blocks the CPU until the ENTIRE device queue is
        // idle — including work that has nothing to do with this readback —
        // so a preview frame waits on the whole pipeline. `Maintain::Poll`
        // returns as soon as the queue has been ticked, which keeps the CPU
        // responsive and lets the loop observe the map callback as soon as
        // the copy completes.
        //
        // The loop is also BOUNDED: a lost device, a reset adapter or a
        // stuck queue must not hang the render thread forever. The timeout
        // turns a hang into an error the caller can report — and the
        // retired `rx.recv()` had no timeout at all.
        //
        // The sleep BACKS OFF. A fixed 200 µs sleep means ~5000 driver polls
        // per second of GPU time, and each poll is a driver round-trip: under
        // load that overhead was visible as a half-second stall on a 4×4
        // readback. A short first sleep keeps the common case tight, and the
        // backoff bounds the number of polls for a slow copy.
        const READBACK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
        const POLL_BACKOFF: [std::time::Duration; 4] = [
            std::time::Duration::from_micros(50),
            std::time::Duration::from_micros(200),
            std::time::Duration::from_micros(1000),
            std::time::Duration::from_micros(5000),
        ];
        let deadline = std::time::Instant::now() + READBACK_TIMEOUT;
        let mut map_result = None;
        let mut attempt: u32 = 0;
        loop {
            self.device.device.poll(wgpu::Maintain::Poll);
            match rx.try_recv() {
                Ok(result) => {
                    map_result = Some(result);
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    anyhow::bail!(
                        "[GPU_READBACK] the map callback channel closed before the readback resolved (frame {frame_idx})"
                    );
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    if std::time::Instant::now() >= deadline {
                        anyhow::bail!(
                            "[GPU_READBACK] timed out after {READBACK_TIMEOUT:?} waiting for the GPU readback (frame {frame_idx})"
                        );
                    }
                    // A short sleep, not a hot spin: the GPU needs wall time
                    // to finish the copy.
                    std::thread::sleep(POLL_BACKOFF[(attempt / 8) as usize % POLL_BACKOFF.len()]);
                    attempt = attempt.saturating_add(1);
                }
            }
        }
        map_result
            .context("Failed to receive map notification")?
            .context("Failed to map the readback buffer")?;

        let data = buffer_slice.get_mapped_range();
        let mut rgba = Vec::with_capacity((row_pitch * readback_h) as usize);
        for row in 0..readback_h as usize {
            let offset = row * padded_row_pitch as usize;
            rgba.extend_from_slice(&data[offset..offset + row_pitch as usize]);
        }
        drop(data);
        buffer.unmap();

        // The slot is free again now: the map resolved, the bytes were copied
        // out and the buffer is unmapped.
        self.readback_ring
            .release(buffer, readback_w, readback_h, padded_row_pitch);

        // Stage 10: Final Output texture stats
        log_texture_diag(
            frame_idx, "readback", "readback", &rgba, readback_w, readback_h,
        );

        Ok(rgba)
    }
}

// â”€â”€ Topological sort â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

fn topological_order(graph: &ner_render_graph::RenderGraph) -> Result<Vec<&str>> {
    let n = graph.nodes.len();
    let mut in_degree: HashMap<&str, u32> = HashMap::new();
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();

    for node in &graph.nodes {
        let nid = node.node_id();
        in_degree.entry(nid).or_insert(0);
        adj.entry(nid).or_default();
    }

    for node in &graph.nodes {
        let nid = node.node_id();
        let targets: Vec<&str> = match node {
            RenderNode::Transform { input, .. } => vec![&input.node_id],
            RenderNode::Crop { input, .. } => vec![&input.node_id],
            RenderNode::Copy { input, .. } => vec![&input.node_id],
            RenderNode::EffectStack { input, .. } => vec![&input.node_id],
            RenderNode::Transition {
                input_a, input_b, ..
            } => {
                vec![&input_a.node_id, &input_b.node_id]
            }
            RenderNode::Composite { layers, .. } => {
                layers.iter().map(|l| l.input.node_id.as_str()).collect()
            }
            RenderNode::Adjustment { input, .. } => vec![&input.node_id],
            RenderNode::MaskNode { input, .. } => vec![&input.node_id],
            RenderNode::GlobalGrading { input, .. } | RenderNode::Output { input, .. } => {
                vec![&input.node_id]
            }
            _ => vec![],
        };

        for target in &targets {
            if let Some(edges) = adj.get_mut(target) {
                edges.push(nid);
                *in_degree.entry(nid).or_insert(0) += 1;
            }
        }
    }

    let mut queue: Vec<&str> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut sorted = Vec::with_capacity(n);
    let mut visited = HashSet::new();

    while let Some(id) = queue.pop() {
        if !visited.insert(id) {
            continue;
        }
        sorted.push(id);
        if let Some(neighbors) = adj.get(id) {
            for &next in neighbors {
                if let Some(deg) = in_degree.get_mut(next) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push(next);
                    }
                }
            }
        }
    }

    if sorted.len() != n {
        anyhow::bail!(
            "Cycle in RenderGraph: sorted {} of {} nodes",
            sorted.len(),
            n
        );
    }
    Ok(sorted)
}

fn blend_mode_to_f32(mode: &BlendMode) -> f32 {
    match mode {
        BlendMode::Normal => 0.0,
        BlendMode::Dissolve => 16.0,
        BlendMode::Multiply => 1.0,
        BlendMode::Screen => 2.0,
        BlendMode::Overlay => 3.0,
        BlendMode::Darken => 4.0,
        BlendMode::Lighten => 5.0,
        BlendMode::ColorDodge => 6.0,
        BlendMode::ColorBurn => 7.0,
        BlendMode::HardLight => 8.0,
        BlendMode::SoftLight => 9.0,
        BlendMode::Difference => 10.0,
        BlendMode::Exclusion => 11.0,
        BlendMode::Hue => 12.0,
        BlendMode::Saturation => 13.0,
        BlendMode::Color => 14.0,
        BlendMode::Luminosity => 15.0,
        BlendMode::LinearBurn => 17.0,
        BlendMode::DarkerColor => 18.0,
        BlendMode::LinearDodge => 19.0,
        BlendMode::LighterColor => 20.0,
        BlendMode::VividLight => 21.0,
        BlendMode::LinearLight => 22.0,
        BlendMode::PinLight => 23.0,
        BlendMode::HardMix => 24.0,
        BlendMode::Subtract => 25.0,
        BlendMode::Divide => 26.0,
    }
}

/// Crop an RGBA region out of a full-frame buffer, matching the bounding-box
/// arithmetic used by `render_text_node` (`w = (bx1 - bx0).max(1.0)` etc.) so
/// the crop has the exact same dimensions as the `cpu_raster` record for the
/// same node. Returns `None` when the region lies entirely outside the frame.
/// Forensic-only â€” never touches rendering.
fn crop_rgba(
    frame: &[u8],
    frame_w: u32,
    frame_h: u32,
    bounds: (f64, f64, f64, f64),
) -> Option<(Vec<u8>, u32, u32)> {
    let (bx0, by0, bx1, by1) = bounds;
    let w = ((bx1 - bx0).max(1.0)) as u32;
    let h = ((by1 - by0).max(1.0)) as u32;
    let x0 = bx0.max(0.0) as usize;
    let y0 = by0.max(0.0) as usize;
    let x1 = ((x0 as u32 + w).min(frame_w)) as usize;
    let y1 = ((y0 as u32 + h).min(frame_h)) as usize;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let cw = (x1 - x0) as u32;
    let ch = (y1 - y0) as u32;
    let row_bytes = cw as usize * 4;
    let mut crop = vec![0u8; row_bytes * ch as usize];
    for row in 0..ch as usize {
        let src_start = ((y0 + row) * frame_w as usize + x0) * 4;
        let dst_start = row * row_bytes;
        crop[dst_start..dst_start + row_bytes]
            .copy_from_slice(&frame[src_start..src_start + row_bytes]);
    }
    Some((crop, cw, ch))
}

#[cfg(test)]
mod transform_regression_tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;

    /// Regression test for the "GPU transform erases the text texture" report.
    /// Renders a known-nonzero (solid opaque) source texture through
    /// `render_transform` at scale 1.0 and 0.85 and asserts the OUTPUT contains
    /// at least one non-transparent pixel. This isolates the Transform stage
    /// from the text rasterizer / composite: if this passes, the transform is
    /// not the cause of a missing text layer (the real cause is elsewhere).
    #[tokio::test]
    async fn transform_preserves_nonzero_source_at_scale_1_and_0_85() {
        let dev = match GpuDevice::new().await.expect("GpuDevice::new panicked") {
            Some(d) => d,
            None => {
                eprintln!("SKIP transform_regression_tests: no GPU adapter available");
                return;
            }
        };
        let mut exec = RenderGraphExecutor::new(dev);

        // Known nonzero source: fully opaque red.
        let (sw, sh) = (64u32, 32u32);
        let mut rgba = vec![0u8; (sw * sh * 4) as usize];
        for p in rgba.chunks_mut(4) {
            p[0] = 255;
            p[1] = 0;
            p[2] = 0;
            p[3] = 255;
        }
        let tex = Arc::new(exec.create_render_target(sw, sh, "src").0);
        exec.write_texture_aligned(&tex, &rgba, sw, sh, "src");

        let node_id = "src".to_string();
        let mut prev: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();
        prev.insert(node_id.clone(), tex);

        for &scale in &[1.0_f64, 0.85_f64] {
            let out = exec
                .render_transform(
                    "t",
                    &Port::new(&node_id),
                    0.5 * sw as f64,
                    0.5 * sh as f64,
                    scale,
                    scale,
                    0.0,
                    0.5,
                    0.5,
                    false,
                    false,
                    sw as f32,
                    sh as f32,
                    &prev,
                    0,
                )
                .expect("render_transform failed");
            let (ow, oh) = (out.size().width, out.size().height);
            let pixels = exec
                .readback_texture(&out, ow, oh, 0)
                .expect("readback failed");
            let nonzero = pixels.chunks(4).any(|p| p[3] > 0);
            assert!(
                nonzero,
                "Transform at scale {} produced an entirely empty (all-zero) output texture",
                scale
            );
        }
    }
}

// â”€â”€â”€ Parity probe (verification only) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
//
// Renders a single transition kind at an explicit `progress` against two solid
// source textures (red = outgoing, blue = incoming) and returns the raw RGBA8
// readback. This lets the transition-parity harness compare the native WGSL
// implementation byte-for-byte against the Preview (WebGL TransitionEngine)
// output at the *same* `progress` â€” the only meaningful parity check.

impl RenderGraphExecutor {
    pub fn render_transition_probe(
        &mut self,
        kind: &str,
        progress: f64,
        params: &HashMap<String, f64>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>> {
        let w = width.max(1);
        let h = height.max(1);

        let make_src = |exec: &RenderGraphExecutor, r: u8, g: u8, b: u8| -> Arc<wgpu::Texture> {
            let tex = exec.device.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("parity_src"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let mut data = vec![0u8; (w * h * 4) as usize];
            for px in data.chunks_mut(4) {
                px[0] = r;
                px[1] = g;
                px[2] = b;
                px[3] = 255;
            }
            exec.write_texture_aligned(&tex, &data, w, h, "parity_src");
            Arc::new(tex)
        };

        let a = make_src(self, 255, 0, 0);
        let b = make_src(self, 0, 0, 255);
        let mut previous: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();
        previous.insert("a".to_string(), a);
        previous.insert("b".to_string(), b);

        let tex = self.render_transition(
            "parity",
            &Port::new("a"),
            &Port::new("b"),
            progress,
            kind,
            params,
            &previous,
        )?;
        self.readback_texture(&tex, w, h, 0)
    }
}

#[cfg(test)]
mod transition_parity_probe_tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;

    const W: u32 = 64;
    const H: u32 = 64;

    fn out_dir() -> PathBuf {
        let d = std::env::var("TRANSITION_PARITY_DIR")
            .unwrap_or_else(|_| "D:/caption-tool-master/verify/frames".to_string());
        let p = PathBuf::from(d);
        std::fs::create_dir_all(&p).ok();
        p
    }

    /// Dump native (WGSL) transition frames for a curated set of kinds at fixed
    /// progress values, so they can be diffed against the Preview (WebGL)
    /// `TransitionEngine` output produced by `verify/capture-preview.mjs`.
    /// Frames written as `<dir>/native_<kind>_<p>.rgba`.
    #[tokio::test]
    async fn dump_native_parity_frames() {
        let dev = match GpuDevice::new().await.expect("GpuDevice::new panicked") {
            Some(d) => d,
            None => {
                eprintln!("SKIP dump_native_parity_frames: no GPU adapter available");
                return;
            }
        };
        let mut exec = RenderGraphExecutor::new(dev);

        // Driven by the authoritative native supported-set (single source of
        // truth for what Rust can render). Native kind names only; kind list is
        // no longer hand-maintained here.
        let kinds = ner_evaluation::types::SUPPORTED_TRANSITION_KINDS;
        let progress = [0.0_f64, 0.25, 0.5, 0.75, 1.0];
        let out = out_dir();
        let params = HashMap::new();

        for &kind in kinds {
            for &p in &progress {
                match exec.render_transition_probe(kind, p, &params, W, H) {
                    Ok(rgba) => {
                        let path = out.join(format!("native_{}_{}.rgba", kind, (p * 100.0) as u32));
                        std::fs::write(&path, &rgba).ok();
                        println!(
                            "[PARITY-NATIVE] wrote {} ({} bytes)",
                            path.display(),
                            rgba.len()
                        );
                    }
                    Err(e) => eprintln!("[PARITY-NATIVE] {}@{} FAILED: {:?}", kind, p, e),
                }
            }
        }
    }
}

// â”€â”€â”€ Effect shader validation â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
//
// Every effect kind's generated WGSL is parsed AND validated with naga at
// test time. A syntax or type error (e.g. Rust-isms like `.powf()` that wgpu
// rejects at export) must fail here in CI, never in a running export.
#[cfg(test)]
mod effect_shader_validation_tests {
    use super::*;
    use ner_evaluation::types::{EffectParams, PipelineStage};
    use ner_render_graph::types::EffectOp;

    /// One representative kind per `effect_fragment_shader` match arm (each
    /// arm in the CSS-FX family shares one body, but every kind is listed so a
    /// future per-kind arm can never skip validation).
    const ALL_EFFECT_KINDS: &[&str] = &[
        "brightness",
        "contrast",
        "saturate",
        "saturation",
        "hue-rotate",
        "sepia",
        "grayscale",
        "invert",
        "tint",
        "blur",
        "gaussian-blur",
        "sharpen",
        "color-balance",
        "extract",
        "lumetri-color",
        "asc-cdl",
        "brightness-contrast",
        "levels",
        "procamp",
        "posterize",
        "video-limiter",
        "lighting-effects",
        "glow",
        "camera-blur",
        "directional-blur",
        "unsharp-mask",
        "reduce-interlace-flicker",
        "lens-distortion",
        "magnify",
        "mirror",
        "offset",
        "spherize",
        "turbulent-displace",
        "twirl",
        "wave-warp",
        "fi-camera-shake-fx",
        "fi-alpha-fx",
        "fi-blur-fx",
        "fi-vignette-fx",
        "fi-mosaic-fx",
        "fi-rounded-crop-fx",
        "fi-stroke-fx",
        "fi-long-shadow-fx",
        "fi-echo-glow-fx",
        "fi-edge-glow-fx",
        "fi-rgb-split-fx",
        "fi-bokeh-blur-fx",
        "fi-focus-blur-fx",
        "fi-glint-fx",
        "fi-light-leaks-fx",
        "fi-volumetric-rays-fx",
        "fi-wonder-glow-fx",
    ];

    fn op(kind: &str) -> EffectOp {
        EffectOp {
            effect_id: format!("test_{}", kind),
            kind: kind.to_string(),
            params: EffectParams::default(),
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
        }
    }

    #[test]
    fn every_effect_kind_generates_valid_wgsl() {
        let mut failures = Vec::new();
        for &kind in ALL_EFFECT_KINDS {
            let source = match RenderGraphExecutor::effect_fragment_shader(&op(kind)) {
                Ok(s) => s,
                Err(e) => {
                    failures.push(format!("{}: generation failed: {:?}", kind, e));
                    continue;
                }
            };
            let module = match naga::front::wgsl::parse_str(&source) {
                Ok(m) => m,
                Err(e) => {
                    failures.push(format!(
                        "{}: parse error: {}",
                        kind,
                        e.emit_to_string(&source)
                    ));
                    continue;
                }
            };
            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::default(),
            );
            if let Err(e) = validator.validate(&module) {
                failures.push(format!(
                    "{}: validation error: {}",
                    kind,
                    e.emit_to_string(&source)
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "invalid effect shaders:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn unknown_effect_kind_is_rejected_not_silently_rendered() {
        let err = RenderGraphExecutor::effect_fragment_shader(&op("no-such-effect"));
        assert!(err.is_err(), "unknown kind must bail");
    }
}
