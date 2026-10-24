pub const FULLSCREEN_QUAD_VERT: &str = r"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen_quad(@builtin(vertex_index) idx: u32) -> VertexOutput {
    let pos = vec2<f32>(
        select(-1.0, 1.0, idx == 1u || idx == 4u || idx == 5u),
        select(-1.0, 1.0, idx == 2u || idx == 3u || idx == 5u),
    );
    let uv = vec2<f32>(
        select(0.0, 1.0, idx == 1u || idx == 4u || idx == 5u),
        select(1.0, 0.0, idx == 2u || idx == 3u || idx == 5u),
    );
    return VertexOutput(vec4(pos, 0.0, 1.0), uv);
}
";

/// Copy/passthrough: samples input texture at UV, outputs RGBA.
pub const COPY_FRAGMENT: &str = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_copy(input: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(input_texture, input_sampler, input.uv);
}
";

/// Transform: maps output pixel position back to source UV using affine transform.
pub const TRANSFORM_FRAGMENT: &str = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct TransformParams {
    output_size: vec2<f32>,
    position: vec2<f32>,
    scale: vec2<f32>,
    anchor: vec2<f32>,
    rotate_cos: f32,
    rotate_sin: f32,
    source_size: vec2<f32>,
    flip_x: f32,
    flip_y: f32,
};
@group(0) @binding(2) var<uniform> params: TransformParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_transform(input: VertexOutput) -> @location(0) vec4<f32> {
    // Inverse mapping. The transform output texture is box-sized
    // (`source_size * scale`); `position` is the RESOLVED box-local pivot
    // (`anchor * box_size`, set by the render-graph builder per
    // TRANSFORM_CONTRACT.md §2.1/§6) — the anchor point's position in the
    // output texture's pixel space. The pivot is the FIXED point of
    // scale/rotate, so the builder passes `anchor * source_size` (the UNSCALED
    // box) — never `anchor * dst_size`, which would drift the anchor by
    // (scale − 1). So:
    //   rel = (output px) - pivot
    //   rotate/undo-scale in that offset space
    //   source px = rotated offset + anchor_px  (anchor expressed in SOURCE px)
    // anchor must be added AFTER the transform as the source-space reference,
    // not injected into `rel` before rotation/scaling. This renderer never
    // derives placement from the anchor; it consumes the resolved pivot.
    let frag_coord = input.uv * params.output_size;
    // `anchor_px` is the anchor expressed in SOURCE pixels (`anchor × source_size`),
    // which equals the builder-resolved pivot — both derive from the unscaled
    // box. dst_size already includes `|scale|`, so using it
    // here would make the sampled source point drift by `(scale - 1)` at the
    // pivot — correct only when |scale| == 1. At the output pivot
    // (`params.position == anchor × source_size`) the source point displayed must
    // be `anchor × source_size`, independent of scale.
    let anchor_px = params.anchor * params.source_size;
    let rel = frag_coord - params.position;

    // Forward rotation must be R(+θ) to match the browser Preview and the
    // project's own canvas-renderer reference (both rotate by +θ about the
    // anchor). This is the INVERSE (sampling) map, so we apply R(−θ) here:
    // `src - anchor_px = (1/scale) · R(−θ) · (frag - pivot)`, which inverts to
    // `frag = pivot + scale · R(+θ) · (src - pivot)`. (Previously the sine
    // terms had the opposite sign, rotating the export the wrong way.)
    let rx = rel.x * params.rotate_cos + rel.y * params.rotate_sin;
    let ry = -rel.x * params.rotate_sin + rel.y * params.rotate_cos;

    let inv_scale = vec2(1.0, 1.0) / max(abs(params.scale), vec2(0.0001, 0.0001));
    var src = vec2(rx * inv_scale.x, ry * inv_scale.y) + anchor_px;

    if params.flip_x > 0.5 { src.x = params.source_size.x - 1.0 - src.x; }
    if params.flip_y > 0.5 { src.y = params.source_size.y - 1.0 - src.y; }

    let uv = src / params.source_size;
    if uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 {
        return vec4(0.0, 0.0, 0.0, 0.0);
    }
    return textureSample(input_texture, input_sampler, uv);
}
";


/// GPU-side uniform layout for `TransformParams` (see `TRANSFORM_FRAGMENT`).
///
/// This Rust struct is the single source of truth for the uniform ABI and
/// matches the WGSL `TransformParams` struct field-for-field. Under WGSL
/// alignment rules, `vec2<f32>` members are 8-byte aligned and 8 bytes in
/// size, `f32` members are 4-byte aligned and 4 bytes in size. The offsets
/// below are asserted at test time against those expectations; do not
/// reorder fields or change types without updating both the WGSL struct and
/// the layout test.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TransformParams {
    /// 0 — render-target size in pixels.
    pub output_size: [f32; 2],
    /// 8 — resolved box-local pivot: the anchor point's position in the
    /// output (box-sized) texture's pixel space. Set by the builder.
    pub position: [f32; 2],
    /// 16 — scale applied to the source.
    pub scale: [f32; 2],
    /// 24 — normalized (0-1) anchor; `anchor × source_size` = the fixed pivot.
    pub anchor: [f32; 2],
    /// 32 — cos(rotation in radians).
    pub rotate_cos: f32,
    /// 36 — sin(rotation in radians).
    pub rotate_sin: f32,
    /// 40 — source texture size in pixels.
    pub source_size: [f32; 2],
    /// 48 — 1.0 to flip horizontally, else 0.0.
    pub flip_x: f32,
    /// 52 — 1.0 to flip vertically, else 0.0.
    pub flip_y: f32,
}

impl TransformParams {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        output_width: f32,
        output_height: f32,
        position: [f32; 2],
        scale: [f32; 2],
        anchor: [f32; 2],
        rotate_radians: f32,
        source_width: f32,
        source_height: f32,
        flip_x: bool,
        flip_y: bool,
    ) -> Self {
        Self {
            output_size: [output_width, output_height],
            position,
            scale,
            anchor,
            rotate_cos: rotate_radians.cos(),
            rotate_sin: rotate_radians.sin(),
            source_size: [source_width, source_height],
            flip_x: if flip_x { 1.0 } else { 0.0 },
            flip_y: if flip_y { 1.0 } else { 0.0 },
        }
    }
}

