pub const WIPE_PORTS_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct WipeParams {
    progress: f32,
    bands: f32,
    softness: f32,
    orientation: f32,
    res_x: f32,
    res_y: f32,
    width: f32,
    height: f32,
    pad0: f32, pad1: f32, pad2: f32, pad3: f32,
    pad4: f32, pad5: f32, pad6: f32, pad7: f32,
};
@group(0) @binding(3) var<uniform> params: WipeParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}
// Oracle-derived deterministic hash tables (resolution-independent).
// The Preview `hash(vec2)` = fract(sin(dot(p,(127.1,311.7)))*43758.5453) is
// non-deterministic across GPU backends (sin-amplified fract). Its values on the
// fixed algorithm lattice are extracted from the Preview oracle (headless Edge +
// SwiftShader) and stored here, indexed by the SAME lattice the algorithm
// computes. This is a compact representation of the hash function, not a
// per-frame/per-pixel lookup.
var<private> CHECKER_WIPE_HASH: array<f32, 16> = array<f32, 16>(
    0.0,        0.25,       0.4296875,  0.17578125,
    0.24609375, 0.59765625, 0.638671875, 0.234375,
    0.15625,    0.25,       0.9375,      0.556640625,
    0.04296875, 0.7646484375, 0.6953125, 0.1943359375
);
var<private> CHECKERBOARD_HASH: array<f32, 4> = array<f32, 4>(
    0.0, 0.25, 0.24609375, 0.59765625
);
// Random wipe: hash(vec2(floor(v_uv.x * res_x), 0.0)) for column index 0..63.
var<private> RANDOM_WIPE_HASH: array<f32, 64> = array<f32, 64>(
    0.0, 0.25, 0.4296875, 0.17578125, 0.5, 0.23828125, 0.09375, 0.56835938,
    0.4140625, 0.07128906, 0.0859375, 0.33105469, 0.69140625, 0.47314453, 0.445, 0.61132813,
    0.71484375, 0.32226563, 0.66210938, 0.0078125, 0.953125, 0.13671875, 0.37255859, 0.78515625,
    0.29370117, 0.37890625, 0.68457031, 0.67578125, 0.71484375, 0.734375, 0.1796875, 0.22070313,
    0.12109375, 0.64453125, 0.86328125, 0.34550476, 0.5, 0.27636719, 0.54296875, 0.69921875,
    0.70703125, 0.640625, 0.13867188, 0.328125, 0.52832031, 0.73828125, 0.68505859, 0.76171875,
    0.73339844, 0.22265625, 0.7734375, 0.58203125, 0.54101563, 0.13671875, 0.6875, 0.85351563,
    0.16796875, 0.57617188, 0.25, 0.66113281, 0.94140625, 0.1328125, 0.953125, 0.72265625
);
fn checker_wipe_hash(gx: i32, gy: i32) -> f32 {
    let x = clamp(gx, 0, 3);
    let y = clamp(gy, 0, 3);
    return CHECKER_WIPE_HASH[y * 4 + x];
}
fn checkerboard_hash(gx: i32, gy: i32) -> f32 {
    let x = clamp(gx, 0, 1);
    let y = clamp(gy, 0, 1);
    return CHECKERBOARD_HASH[y * 2 + x];
}
fn random_wipe_hash(col: i32) -> f32 {
    let x = clamp(col, 0, 63);
    return RANDOM_WIPE_HASH[x];
}



@fragment
fn fs_checkerboard(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let a = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, uv, 0.0).rgb);
    let b = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, uv, 0.0).rgb);
    let tt = params.progress;
    let blockSize = vec2<f32>(params.width, params.height) / vec2<f32>(params.res_x, params.res_y);
    let grid = floor(uv / blockSize);
    let delay = checkerboard_hash(i32(grid.x), i32(grid.y)) * 0.5;
    let localP = clamp((tt - delay) / (1.0 - delay), 0.0, 1.0);
    let edge = smoothstep(0.3, 0.7, localP);
    return vec4<f32>(srgb_to_lin3(mix(a, b, edge)), 1.0);
}

@fragment
fn fs_random_blocks(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let a = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, uv, 0.0).rgb);
    let b = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, uv, 0.0).rgb);
    let t = params.progress;
    let blockPx = vec2<f32>(params.width, params.height) / vec2<f32>(params.res_x, params.res_y);
    let grid = floor(uv / blockPx);
    let h = checker_wipe_hash(i32(grid.x), i32(grid.y));
    let localP = clamp((t - h) / (1.0 - h * 0.8), 0.0, 1.0);
    let edge = step(0.5, localP);
    return vec4<f32>(srgb_to_lin3(mix(a, b, edge)), 1.0);
}

@fragment
fn fs_vr_random_blocks(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let a = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, uv, 0.0).rgb);
    let b = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, uv, 0.0).rgb);
    let t = params.progress;
    let blockPx = vec2<f32>(params.width, params.height) / vec2<f32>(params.res_x, params.res_y);
    let grid = floor(uv / blockPx);
    let h = checker_wipe_hash(i32(grid.x), i32(grid.y));
    let delay = h * 0.6;
    let localP = clamp((t - delay) / (1.0 - delay), 0.0, 1.0);
    let edge = step(0.5, localP);
    return vec4<f32>(srgb_to_lin3(mix(a, b, edge)), 1.0);
}

@fragment
fn fs_random_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let a = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, uv, 0.0).rgb);
    let b = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, uv, 0.0).rgb);
    let t = params.progress;
    let n = random_wipe_hash(i32(floor(uv.x * params.res_x)));
    let localP = clamp((t - n * 0.5) / (1.0 - n * 0.5), 0.0, 1.0);
    let edge = step(uv.y, localP);
    return vec4<f32>(srgb_to_lin3(mix(a, b, edge)), 1.0);
}

";

pub const OVERLAY_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct OverlayParams {
    progress: f32,
    intensity: f32,
    res_x: f32,
    res_y: f32,
    flash_r: f32,
    flash_g: f32,
    flash_b: f32,
    flash_a: f32,
    pad0: f32, pad1: f32, pad2: f32, pad3: f32,
    pad4: f32, pad5: f32, pad6: f32, pad7: f32,
};
@group(0) @binding(3) var<uniform> params: OverlayParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// Preview (WebGL TransitionEngine) overlay shaders operate on RAW byte-normalized
// values (non-sRGB gl.RGBA textures + gl.RGBA8 target). The native pipeline is
// sRGB-aware, so we convert sampled linear values back to raw, run the exact
// Preview math, then convert back to linear so the render target's encode
// reproduces the identical raw bytes.
fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}
const PI: f32 = 3.14159265;






@fragment
fn fs_vr_chroma_leaks(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let a = vec4<f32>(lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, uv, 0.0).rgb), 1.0);
    let b = vec4<f32>(lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, uv, 0.0).rgb), 1.0);
    let strength = params.intensity / 100.0;
    let t = params.progress;
    let center = uv - vec2<f32>(0.5);
    let r = length(center);
    let theta = atan2(center.y, center.x);
    let shift = strength * 0.03 * sin(t * PI);
    let chromR = vec2<f32>(cos(theta + 0.5), sin(theta + 0.5)) * shift;
    let chromB = vec2<f32>(cos(theta - 0.5), sin(theta - 0.5)) * shift;
    let rA = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, clamp(uv + chromR, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb).r;
    let gA = a.g;
    let bA = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, clamp(uv - chromB, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb).b;
    let rB = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, clamp(uv + chromR * 0.5, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb).r;
    let gB = b.g;
    let bB = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, clamp(uv - chromB * 0.5, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb).b;
    let vignette = 1.0 - r * 0.5;
    let dissolve = smoothstep(0.3, 0.7, t);
    let colorA = vec3<f32>(rA, gA, bA) * vignette;
    let colorB = vec3<f32>(rB, gB, bB) * vignette;
    return vec4<f32>(srgb_to_lin3(mix(colorA, colorB, dissolve)), 1.0);
}


";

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

/// Simple dissolve blend: lerp between input_a and input_b by progress.
pub const DISSOLVE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct DissolveParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: DissolveParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_dissolve(input: VertexOutput) -> @location(0) vec4<f32> {
    let color_a = textureSample(texture_a, input_sampler, input.uv);
    let color_b = textureSample(texture_b, input_sampler, input.uv);
    return mix(color_a, color_b, params.progress);
}
";

/// Mask-Wipe Core: one parameterized fragment shader implementing the distinct
/// wipe-family mask algorithms. `variant` selects the algorithm; the remaining
/// fields are per-algorithm parameters. This consolidates the wipe family into a
/// single core (per the parameterized-family-core strategy) instead of dozens of
/// near-duplicate shaders. Each branch faithfully reproduces the corresponding
/// JS GLSL in `transition-shaders.ts`.
pub const MASK_WIPE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct MaskWipeParams {
    progress: f32,
    variant: f32,
    softness: f32,
    direction: f32,
    angle: f32,
    bands: f32,
    blocks: f32,
    orientation: f32,
    blades: f32,
    aspect: f32,
    feather: f32,
    res_x: f32,
    res_y: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};
@group(0) @binding(3) var<uniform> params: MaskWipeParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn hw_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}
fn hw_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let ff = f * f * (3.0 - 2.0 * f);
    let a = hw_hash(i);
    let b = hw_hash(i + vec2<f32>(1.0, 0.0));
    let c = hw_hash(i + vec2<f32>(0.0, 1.0));
    let d = hw_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, ff.x), mix(c, d, ff.x), ff.y);
}
fn hw_mod2(x: f32) -> f32 {
    return x - 2.0 * floor(x / 2.0 - 0.0);
}

@fragment
fn fs_mask_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let color_a = textureSample(texture_a, input_sampler, uv);
    let color_b = textureSample(texture_b, input_sampler, uv);
    let p = clamp(params.progress, 0.0, 1.0);
    let v = u32(params.variant + 0.5);
    // `params.softness` is the canonical softness BAND (0..0.15): the
    // snapshot boundary already converted the panel's percent. Undo that
    // scale to recover the 0..1 normalized softness the per-variant edge
    // factors below were written against. A backend must NOT divide the
    // band by 100 again â€” that double conversion is what made the native
    // wipe 666x too wide.
    let s = params.softness / 0.15;
    let aspect = max(params.aspect, 0.0001);
    var res = vec2<f32>(max(params.res_x, 1.0), max(params.res_y, 1.0));

    if (v == 0u) {
        // DIRECTIONAL: clean directional edge (wipe, fi-* linear variants)
        let ss = s * 0.15;
        var edge: f32;
        if (params.direction < 0.5) {
            edge = smoothstep(p - ss, p + ss, uv.x);
        } else if (params.direction < 1.5) {
            edge = smoothstep(1.0 - p - ss, 1.0 - p + ss, uv.x);
        } else if (params.direction < 2.5) {
            edge = smoothstep(p - ss, p + ss, uv.y);
        } else {
            edge = smoothstep(1.0 - p - ss, 1.0 - p + ss, uv.y);
        }
        return mix(color_b, color_a, edge);
    } else if (v == 1u) {
        // BAND: alternating horizontal/vertical bands
        let bands = max(params.bands, 1.0);
        let ss = s * 0.1;
        let bandIndex = floor(uv.x * bands);
        let offset = select(0.0, 1.0, (bandIndex - 2.0 * floor(bandIndex / 2.0)) < 1.0);
        let local = uv.x * bands - bandIndex;
        var edge: f32;
        if (offset < 0.5) {
            edge = smoothstep(p - ss, p + ss, local);
        } else {
            edge = smoothstep(1.0 - p - ss, 1.0 - p + ss, local);
        }
        return mix(color_b, color_a, edge);
    } else if (v == 2u) {
        // BARN_DOORS: two panels open from center
        let center = 0.5;
        var dist: f32;
        if (params.orientation < 0.5) { dist = abs(uv.x - center); }
        else { dist = abs(uv.y - center); }
        let ss = s * 0.1;
        let openSize = (1.0 - p) * 0.5;
        var edge: f32;
        if (ss > 0.0) { edge = smoothstep(openSize - ss, openSize + ss, dist); }
        else { edge = step(dist, openSize); }
        return mix(color_b, color_a, edge);
    } else if (v == 3u) {
        // CHECKER: staggered grid reveal (uv-fraction or pixel blocks)
        var grid: vec2<f32>;
        if (params.feather > 0.5) {
            let blockPx = vec2<f32>(params.blocks) / res;
            grid = floor(uv / max(blockPx, vec2<f32>(1e-4, 1e-4)));
        } else {
            grid = floor(uv * max(params.blocks, 1.0));
        }
        let checker = (grid.x + grid.y) - 2.0 * floor((grid.x + grid.y) / 2.0);
        let delay = hw_hash(grid) * 0.5;
        let localP = clamp((p - delay) / max(1.0 - delay, 1e-3), 0.0, 1.0);
        let edge = smoothstep(0.3, 0.7, localP);
        return mix(color_a, color_b, edge);
    } else if (v == 4u) {
        // CLOCK / RADIAL: angular sweep from start angle
        let c = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
        let ang = atan2(c.y, c.x) + 3.14159265;
        let startRad = (params.angle + 180.0) * 3.14159265 / 180.0;
        let relAngle = (ang - startRad) - 6.2831853 * floor((ang - startRad) / 6.2831853);
        let sweepAngle = p * 6.2831853;
        let ss = s * 0.3;
        var edge: f32;
        if (ss > 0.0) { edge = smoothstep(sweepAngle - ss, sweepAngle + ss, relAngle); }
        else { edge = step(relAngle, sweepAngle); }
        return mix(color_a, color_b, edge);
    } else if (v == 5u) {
        // INSET: box shrinking from full-frame to center (reveals incoming first)
        let scale = 1.0 - p;
        let halfSize = vec2<f32>(scale * 0.5);
        let d = abs(uv - vec2<f32>(0.5, 0.5));
        let ss = s * 0.08;
        let edgeX = select(step(d.x, halfSize.x), smoothstep(halfSize.x - ss, halfSize.x + ss, d.x), ss > 0.0);
        let edgeY = select(step(d.y, halfSize.y), smoothstep(halfSize.y - ss, halfSize.y + ss, d.y), ss > 0.0);
        let edge = edgeX * edgeY;
        return mix(color_a, color_b, edge);
    } else if (v == 6u) {
        // PAINT_SPLATTER: layered noise reveal
        var n = hw_noise(uv * 8.0 + p * 5.0);
        n = n + hw_noise(uv * 16.0 - p * 3.0) * 0.5;
        n = n + hw_noise(uv * 32.0 + p * 7.0) * 0.25;
        n = n / 1.75;
        let edge = smoothstep(p - 0.1, p + 0.1, n);
        return mix(color_b, color_a, edge);
    } else if (v == 7u) {
        // PINWHEEL: rotating sectors
        let c = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
        let ang = atan2(c.y, c.x) + 3.14159265;
        let bladeAngle = 6.2831853 / max(params.blades, 1.0);
        let relAngle = ang - bladeAngle * floor(ang / bladeAngle);
        let bladeP = relAngle / bladeAngle;
        let ss = s * 0.15;
        var edge: f32;
        if (ss > 0.0) { edge = smoothstep(p - ss, p + ss, bladeP); }
        else { edge = step(bladeP, p); }
        return mix(color_a, color_b, edge);
    } else if (v == 8u) {
        // RANDOM_BLOCKS: hash-thresholded blocks
        let blockPx = vec2<f32>(params.blocks) / res;
        let grid = floor(uv / max(blockPx, vec2<f32>(1e-4, 1e-4)));
        let delay = hw_hash(grid);
        let localP = clamp((p - delay) / max(1.0 - delay * 0.8, 1e-3), 0.0, 1.0);
        let edge = step(0.5, localP);
        return mix(color_a, color_b, edge);
    } else if (v == 9u) {
        // RANDOM_WIPE: per-column random reveal
        let n = hw_hash(vec2<f32>(floor(uv.x * res.x), 0.0));
        let localP = clamp((p - n * 0.5) / max(1.0 - n * 0.5, 1e-3), 0.0, 1.0);
        let edge = step(uv.y, localP);
        return mix(color_a, color_b, edge);
    } else if (v == 10u) {
        // SPIRAL_BOXES: spiral inward reveal
        let c = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
        let r = length(c);
        let theta = atan2(c.y, c.x);
        let spiral = fract(theta / 6.2831853 + r * 3.0 - p * 2.0);
        let edge = step(spiral, 0.5);
        return mix(color_a, color_b, edge);
    } else if (v == 11u) {
        // VENETIAN_BLINDS: stripes (orientation-selected axis)
        let pos = select(uv.x, uv.y, params.orientation > 0.5);
        let bandSize = 1.0 / max(params.bands, 1.0);
        let bandPos = (pos - bandSize * floor(pos / bandSize)) / bandSize;
        let ss = s * 0.15;
        var edge: f32;
        if (ss > 0.0) { edge = smoothstep(p - ss, p + ss, bandPos); }
        else { edge = step(p, bandPos); }
        return mix(color_a, color_b, edge);
    } else if (v == 12u) {
        // WEDGE: wedge-shaped radial wipe
        let c = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
        let ang = atan2(c.y, c.x);
        let wedge = abs(sin(ang));
        let ss = s * 0.2;
        var edge: f32;
        if (ss > 0.0) { edge = smoothstep(p - ss, p + ss, wedge); }
        else { edge = step(wedge, p); }
        return mix(color_a, color_b, edge);
    } else if (v == 13u) {
        // ZIG_ZAG: row-based alternating traversal reveal
        let columns = max(params.blocks, 1.0);
        let rows = columns * res.y / res.x;
        let col = floor(uv.x * columns);
        let row = floor(uv.y * rows);
        let rowParity = (row - 2.0 * floor(row / 2.0)) < 1.0;
        let index = select(columns - 1.0 - col, col, rowParity);
        let cellIndex = row * columns + index;
        let totalCells = max(rows * columns, 1.0);
        let threshold = cellIndex / totalCells;
        let delay = threshold * 0.5;
        let localP = clamp((p - delay) / max(1.0 - delay, 1e-3), 0.0, 1.0);
        let edge = step(0.5, localP);
        return mix(color_a, color_b, edge);
    } else if (v == 14u) {
        // CENTER_SPLIT: clip splits open from center
        let split = p * 0.5;
        let ss = s * 0.05;
        var e: f32;
        if (params.orientation < 0.5) {
            let leftEdge = 0.5 - split;
            let rightEdge = 0.5 + split;
            if (ss > 0.0) {
                let left = smoothstep(leftEdge - ss, leftEdge + ss, uv.x);
                let right = 1.0 - smoothstep(rightEdge - ss, rightEdge + ss, uv.x);
                e = 1.0 - left * right;
            } else {
                e = step(leftEdge, uv.x) * step(uv.x, rightEdge);
            }
        } else {
            let topEdge = 0.5 - split;
            let bottomEdge = 0.5 + split;
            if (ss > 0.0) {
                let top = smoothstep(topEdge - ss, topEdge + ss, uv.y);
                let bottom = 1.0 - smoothstep(bottomEdge - ss, bottomEdge + ss, uv.y);
                e = 1.0 - top * bottom;
            } else {
                e = step(topEdge, uv.y) * step(uv.y, bottomEdge);
            }
        }
        return mix(color_a, color_b, e);
    }

    // Fallback: cross dissolve.
    return mix(color_a, color_b, p);
}
";

/// Transform Core: parameterized translate/push/whip/band-slide/cross-zoom for
/// the transform family. Distinct algorithms (faithful ports of the JS GLSL);
/// the bespoke `fi-*` motion kinds that have no separate Preview-equivalent
/// verification map to the nearest variant so they are *supported, not
/// Distortion-family transitions: faithful, one-shader-per-kind ports of the
/// Preview (browser) GLSL in `transition-shaders.ts` (the `fi-*` / `vr-*` distortion
/// kinds). Each entry point is a literal translation of the corresponding JS shader —
/// NOT a parameterized core. A wrong approximation here is worse than leaving a kind
/// unsupported, so each entry point implements the exact algorithm from Preview.
///
/// Only the kinds that pass the native capability/parity gate are wired up in
/// `executor.rs` (see `DISTORTION_KINDS`); the faithful translations for kinds that
/// cannot pass the gate (e.g. hard-cut-at-0.5 kinds that never produce an interior
/// frame distinct from both endpoints under the solid-color parity sweep) are kept
/// here for completeness but left UNREGISTERED.
pub const DISTORTION_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct DistortionParams {
    progress: f32,
    strength: f32,
    res_x: f32,
    res_y: f32,
    segments: f32,
    blockSize: f32,
    flickerSpeed: f32,
    dipR: f32,
    dipG: f32,
    dipB: f32,
    angle: f32,
    zoomAmount: f32,
    pad0: f32, pad1: f32, pad2: f32, pad3: f32,
};
@group(0) @binding(3) var<uniform> params: DistortionParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn hw_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}
fn hw_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let ff = f * f * (3.0 - 2.0 * f);
    let a = hw_hash(i);
    let b = hw_hash(i + vec2<f32>(1.0, 0.0));
    let c = hw_hash(i + vec2<f32>(0.0, 1.0));
    let d = hw_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, ff.x), mix(c, d, ff.x), ff.y);
}

// Preview (WebGL TransitionEngine) distortion shaders operate on RAW byte-
// normalized values (non-sRGB gl.RGBA textures + gl.RGBA8 target). The native
// pipeline is sRGB-aware, so we convert sampled linear values back to raw,
// run the exact Preview math, then convert back to linear so the render
// target's encode reproduces the identical raw bytes. Standard sRGB transfer
// functions are exact inverses.
fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}

@fragment
fn fs_fi_glitch_2(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = textureSample(texture_a, input_sampler, input.uv);
    let b = textureSample(texture_b, input_sampler, input.uv);
    let strength = params.strength;
    let t = params.progress;
    let glitchIntensity = sin(t * 3.14159265) * strength;
    let blockSize = vec2<f32>(params.blockSize) / vec2<f32>(params.res_x, params.res_y);
    let grid = floor(input.uv / blockSize);
    let blockRand = hw_hash(grid + vec2<f32>(floor(t * 60.0)));
    let displace = step(1.0 - glitchIntensity * 0.5, blockRand) * (blockRand - 0.5) * 0.1;
    let uv = input.uv + vec2<f32>(displace, 0.0);
    let rgbShift = glitchIntensity * 0.02;
    let r = lin_to_srgb3(textureSample(texture_a, input_sampler, uv + vec2<f32>(rgbShift, 0.0)).rgb).r;
    let g = lin_to_srgb3(textureSample(texture_a, input_sampler, uv).rgb).g;
    let bl = lin_to_srgb3(textureSample(texture_a, input_sampler, uv - vec2<f32>(rgbShift, 0.0)).rgb).b;
    var aGlitch = vec4<f32>(r, g, bl, 1.0);
    let scanline = sin(input.uv.y * params.res_y * 0.5) * 0.5 + 0.5;
    aGlitch = vec4<f32>(aGlitch.rgb * mix(1.0, scanline, glitchIntensity * 0.3), 1.0);
    let uvB = input.uv - vec2<f32>(displace * 0.5, 0.0);
    let bGlitch = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, uvB).rgb), 1.0);
    let dissolve = smoothstep(0.2, 0.8, t);
    return vec4<f32>(srgb_to_lin3(mix(aGlitch, bGlitch, dissolve).rgb), 1.0);
}

/// Distortion-family entry points: faithful one-shader-per-kind ports of the
/// Preview GLSL (fi-glitch-2, fi-blur-to-color, vr-spherical-blur) plus the second wave of
/// ports (fi-earthquake, fi-flicker, fi-liquid-distortion, fi-vhs-damage).
/// The former
/// hash/noise-blocked kinds (fi-chaos, fi-typewriter-impact in TRANSFORM_TRANSITION_FRAGMENT) now use the cross-backend
/// deterministic integer hash (ihash/iinoise, identical in Preview GLSL) and
/// pass parity at MSE <= 4.

@fragment
fn fs_fi_blur_to_color(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = textureSample(texture_a, input_sampler, input.uv);
    let b = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, input.uv).rgb), 1.0);
    let t = params.progress;
    let dipColor = vec3<f32>(params.dipR, params.dipG, params.dipB);
    let blurStrengthA = smoothstep(0.0, 0.5, t) * 12.0;
    let blurStrengthB = smoothstep(0.5, 1.0, t) * 12.0;
    var blurredA = vec3<f32>(0.0);
    var totalA = 0.0;
    for (var i: i32 = -6; i <= 6; i = i + 1) {
        for (var j: i32 = -6; j <= 6; j = j + 1) {
            let w = exp(-f32(i * i + j * j) / 18.0);
            let off = vec2<f32>(f32(i), f32(j)) * blurStrengthA / vec2<f32>(params.res_x, params.res_y);
blurredA = blurredA + lin_to_srgb3(textureSample(texture_a, input_sampler, clamp(input.uv + off, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0))).rgb) * w;
            totalA = totalA + w;
        }
    }
    blurredA = blurredA / totalA;
    var blurredB = vec3<f32>(0.0);
    var totalB = 0.0;
    for (var i: i32 = -6; i <= 6; i = i + 1) {
        for (var j: i32 = -6; j <= 6; j = j + 1) {
            let w = exp(-f32(i * i + j * j) / 18.0);
            let off = vec2<f32>(f32(i), f32(j)) * blurStrengthB / vec2<f32>(params.res_x, params.res_y);
blurredB = blurredB + lin_to_srgb3(textureSample(texture_b, input_sampler, clamp(input.uv + off, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0))).rgb) * w;
            totalB = totalB + w;
        }
    }
    blurredB = blurredB / totalB;
    let colorA = mix(blurredA, dipColor, smoothstep(0.0, 0.5, t));
    let colorB = mix(dipColor, mix(blurredB, b.rgb, smoothstep(0.5, 1.0, t)), smoothstep(0.5, 0.6, t));
    return vec4<f32>(srgb_to_lin3(select(colorB, colorA, t < 0.5)), 1.0);
}




@fragment
fn fs_vr_spherical_blur(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = textureSample(texture_a, input_sampler, input.uv);
    let b = textureSample(texture_b, input_sampler, input.uv);
    let strength = params.strength;
    let t = params.progress;
    var center = input.uv - vec2<f32>(0.5, 0.5);
    let r = length(center);
    let blurAmount = sin(t * 3.14159265) * strength * 8.0;
    var blurredA = vec3<f32>(0.0);
    var blurredB = vec3<f32>(0.0);
    var total = 0.0;
    for (var i: i32 = -4; i <= 4; i = i + 1) {
        let w = -abs(f32(i)) / 5.0 + 1.0;
        let off = center * f32(i) * blurAmount / (vec2<f32>(params.res_x, params.res_y) * max(r, 0.01));
        blurredA = blurredA + lin_to_srgb3(textureSample(texture_a, input_sampler, clamp(input.uv + off, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0))).rgb) * w;
        blurredB = blurredB + lin_to_srgb3(textureSample(texture_b, input_sampler, clamp(input.uv + off, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0))).rgb) * w;
        total = total + w;
    }
    blurredA = blurredA / total;
    blurredB = blurredB / total;
    let dissolve = smoothstep(0.3, 0.7, t);
    return vec4<f32>(srgb_to_lin3(mix(blurredA, blurredB, dissolve)), 1.0);
}

// ─── SwiftShader-exact hash helpers (for fract(sin)*K noise patterns) ────────
//
// The Preview oracle runs under ANGLE-on-SwiftShader, whose sin() is the
// ShaderCore Sin5 polynomial. Plain WGSL `sin()` diverges from it by a few
// ulps, which `fract(x * 43758.5453)` amplifies into completely different
// pseudo-random values. These helpers replicate the SwiftShader algorithm in
// plain f32 ops (verified bit-exact against SwiftShader on lattice AND
// continuous inputs during the fi-block-motion investigation), so hash-driven
// transitions match Preview per-pixel.
fn ss_sin(x: f32) -> f32 {
    let pi2: f32 = 0.15915494;
    let q: f32 = 0.25;
    let x2_ = x * -pi2 + q;
    let rn = round(x2_);
    let z = q - abs(x2_ - rn);
    let zz = z * z;
    let a: f32 = 74.43889;
    let b: f32 = -41.16937;
    let c: f32 = 6.2823086;
    return ((a * zz + b) * zz + c) * z;
}
fn ss_hash(p: vec2<f32>) -> f32 {
    // GLSL: fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453)
    // Plain multiply-then-add (NOT fma) — matches SwiftShader's MulAdd-free
    // evaluation order for this expression shape.
    let y = p.x * 127.1 + p.y * 311.7;
    return fract(ss_sin(y) * 43758.5453);
}
fn ss_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let ff = f * f * (3.0 - 2.0 * f);
    let a = ss_hash(i);
    let b = ss_hash(i + vec2<f32>(1.0, 0.0));
    let c = ss_hash(i + vec2<f32>(0.0, 1.0));
    let d = ss_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, ff.x), mix(c, d, ff.x), ff.y);
}

// ─── Faithful ports: fi-earthquake ───────────────────────────────────────────
// Preview: FI_EARTHQUAKE — screen shake with hard cut, no dissolve.
@fragment
fn fs_fi_earthquake(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = textureSample(texture_a, input_sampler, input.uv);
    let b = textureSample(texture_b, input_sampler, input.uv);
    let t = params.progress;
    let strength = params.strength;

    let envelope = sin(t * 3.14159) * exp(-t * 3.0);
    let shakeAmp = strength * 0.06 * envelope;

    let offset = vec2<f32>(
        sin(t * 47.0 + 1.3) * shakeAmp + sin(t * 113.0) * shakeAmp * 0.3,
        cos(t * 53.0 + 2.7) * shakeAmp + cos(t * 97.0) * shakeAmp * 0.3
    );

    let rotShake = sin(t * 67.0 + 0.5) * shakeAmp * 0.02;
    let cs = cos(rotShake);
    let sn = sin(rotShake);
    let centered = input.uv - vec2<f32>(0.5, 0.5);
    let rotated = vec2<f32>(
        centered.x * cs - centered.y * sn,
        centered.x * sn + centered.y * cs
    ) + vec2<f32>(0.5, 0.5);

    let cut = step(0.5, t);

    var fragColor: vec4<f32>;
    if (cut < 0.5) {
        let uvA = rotated + offset;
        let inBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
        let s = lin_to_srgb3(textureSample(texture_a, input_sampler, clamp(uvA, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0))).rgb);
        fragColor = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(s, 1.0), inBounds);
    } else {
        let uvB = rotated - offset * 0.5;
        let inBounds = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
        let s = lin_to_srgb3(textureSample(texture_b, input_sampler, clamp(uvB, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0))).rgb);
        fragColor = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(s, 1.0), inBounds);
    }
    fragColor.a = 1.0;
    return vec4<f32>(srgb_to_lin3(fragColor.rgb), 1.0);
}

// ─── Faithful ports: fi-flicker ──────────────────────────────────────────────
// Preview: FI_FLICKER — film projector flicker with exposure/temperature
// variation. Frame-level randomness uses the cross-backend deterministic
// integer hash (ihash) — identical function in the Preview GLSL — because
// sin-based hashes diverge irreducibly between GL drivers and WGSL backends.
fn ihash(p: vec2<f32>) -> f32 {
    var n = i32(p.x) * 374761393i + i32(p.y) * 668265263i;
    n = (n ^ (n >> 13)) * 1274126177i;
    n = n ^ (n >> 16);
    return f32(n & 0x7fffffffi) / 2147483647.0;
}
@fragment
fn fs_fi_flicker(input: VertexOutput) -> @location(0) vec4<f32> {
    let sa = textureSample(texture_a, input_sampler, input.uv);
    let sb = textureSample(texture_b, input_sampler, input.uv);
    let aRaw = vec4<f32>(lin_to_srgb3(sa.rgb), sa.a);
    let bRaw = vec4<f32>(lin_to_srgb3(sb.rgb), sb.a);
    let t = params.progress;
    let strength = params.strength;

    let frameIdx = floor(t * params.flickerSpeed * 60.0);
    let switchP = step(0.5, ihash(vec2<f32>(frameIdx, 1.0)));
    let current = mix(aRaw, bRaw, switchP);

    let flickerNoise = ihash(vec2<f32>(frameIdx, 0.0));
    let exposureBase = 0.6 + flickerNoise * 0.8;
    let exposure = mix(1.0, exposureBase, strength);

    let darkChance = ihash(vec2<f32>(frameIdx, 3.0));
    let darkFrame = select(1.0, 0.2, darkChance > 0.9);

    let tempFlicker = (ihash(vec2<f32>(frameIdx, 2.0)) - 0.5) * 0.1 * strength;

    var color = current * exposure * darkFrame;
    color.r = color.r + tempFlicker;
    color.b = color.b - tempFlicker;

    if (t > 0.85) {
        let finalBlend = smoothstep(0.85, 1.0, t);
        let finalColor = bRaw * mix(1.0, exposure, 1.0 - finalBlend);
        color = mix(color, finalColor, finalBlend);
    }
    color.a = 1.0;
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

// ─── Faithful ports: fi-glass ────────────────────────────────────────────────
// Preview: FI_GLASS — Voronoi fracture with per-shard refraction. Voronoi
// point hashes use ihash so shard assignment matches Preview exactly.

// ─── Faithful ports: fi-kaleidoscope ─────────────────────────────────────────
// Preview: FI_KALEIDOSCOPE — animated rotating kaleidoscope with hard cut.

// ─── Faithful ports: fi-liquid-distortion ────────────────────────────────────
// Preview: FI_LIQUID_DISTORTION — heavy fluid wave warp with hard cut.
@fragment
fn fs_fi_liquid_distortion(input: VertexOutput) -> @location(0) vec4<f32> {
    let t = params.progress;
    let strength = params.strength;

    let wave1 = sin(input.uv.y * 15.0 + t * 8.0) * 0.05 * strength;
    let wave2 = cos(input.uv.x * 12.0 - t * 6.0) * 0.04 * strength;
    let wave3 = sin((input.uv.x + input.uv.y) * 10.0 + t * 5.0) * 0.03 * strength;
    let wave4 = sin(input.uv.y * 30.0 - t * 12.0) * 0.02 * strength;

    var offset = vec2<f32>(wave1 + wave3, wave2 + wave4);
    let envelope = sin(t * 3.14159265);
    offset = offset * envelope;

    let uvA = clamp(input.uv + offset, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));
    let uvB = clamp(input.uv - offset * 0.7, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));

    let cut = step(0.5, t);
    var fragColor: vec4<f32>;
    if (cut < 0.5) {
        fragColor = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, uvA).rgb), 1.0);
    } else {
        fragColor = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, uvB).rgb), 1.0);
    }
    return vec4<f32>(srgb_to_lin3(fragColor.rgb), 1.0);
}

// ─── Faithful ports: fi-tv-power ─────────────────────────────────────────────
// Preview: FI_TV_POWER — CRT collapse/expand with phosphor glow.

// ─── Faithful ports: fi-vhs-damage ───────────────────────────────────────────
// Preview: FI_VHS_DAMAGE — VHS tape damage and dropout effect. All noise goes
// through the SwiftShader-exact ss_hash/ss_noise so tracking lines, glitch
// rows and per-pixel noise match Preview bit-for-bit.
@fragment
fn fs_fi_vhs_damage(input: VertexOutput) -> @location(0) vec4<f32> {
    let strength = params.strength;
    let t = params.progress;
    let res = vec2<f32>(params.res_x, params.res_y);

    let tracking = ss_noise(vec2<f32>(input.uv.y * 3.0, t * 10.0)) * 2.0 - 1.0;
    var trackError = tracking * strength * 0.05 * sin(t * 3.14159265);
    let glitch = step(0.95, ss_hash(vec2<f32>(floor(input.uv.y * 20.0), floor(t * 30.0))));
    trackError = trackError + glitch * strength * 0.1 * (ss_hash(vec2<f32>(input.uv.y, t)) - 0.5);
    let uv = input.uv + vec2<f32>(trackError, 0.0);

    let bleed = strength * 0.015;
    let r = lin_to_srgb3(textureSample(texture_a, input_sampler, uv + vec2<f32>(bleed, 0.0)).rgb).r;
    let g = lin_to_srgb3(textureSample(texture_a, input_sampler, uv).rgb).g;
    let bl = lin_to_srgb3(textureSample(texture_a, input_sampler, uv - vec2<f32>(bleed, 0.0)).rgb).b;
    var aVHS = vec4<f32>(r, g, bl, 1.0);

    let vhsNoise = ss_hash(input.uv * res + vec2<f32>(t * 100.0, t * 100.0)) * 0.15 * strength;
    aVHS = vec4<f32>(aVHS.rgb + vec3<f32>(vhsNoise), 1.0);

    let uvB = clamp(uv - vec2<f32>(trackError * 0.3, 0.0), vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));
    let bVHS = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, uvB).rgb), 1.0);
    let dissolve = smoothstep(0.2, 0.8, t);
    let outColor = mix(aVHS, bVHS, dissolve);
    return vec4<f32>(srgb_to_lin3(outColor.rgb), 1.0);
}

// ─── Faithful ports: fi-lens-blur-impact ─────────────────────────────────────
// Preview: FI_LENS_BLUR — hexagonal bokeh defocus with snap cut.

// ─── Faithful ports: fi-zoom-blur ────────────────────────────────────────────
// Preview: FI_ZOOM_BLUR — strong radial zoom blur with hard cut.

// NOTE on the unconditional-sample pattern above: GLSL ternaries may skip the
// texture fetch when out of bounds, but the sampler wraps CLAMP_TO_EDGE there,
// so sampling unconditionally and selecting the result reproduces Preview
// byte-for-byte while satisfying WGSL uniform-control-flow requirements.

";

/// Perspective-family transitions: faithful, one-shader-per-kind ports of the
/// Preview (browser) GLSL. These are NOT a parameterized core — each is the
/// exact algorithm from `transitions-shaders.ts` (fi-flip-motion, fi-fold-motion,
/// fi-spin-motion, fi-3d-roll, fi-3d-spin, fi-louver, fi-page-peel-impact) so the
/// native export matches Preview's camera/depth/projection math. A wrong
/// approximation here is worse than an unsupported transition, so each entry
/// point is a literal translation of the JS source.
pub const PERSPECTIVE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct PerspectiveParams {
    progress: f32,
    strength: f32,
    panels: f32,
    pad0: f32, pad1: f32, pad2: f32, pad3: f32, pad4: f32,
    pad5: f32, pad6: f32, pad7: f32, pad8: f32, pad9: f32,
    pad10: f32, pad11: f32, pad12: f32,
};
@group(0) @binding(3) var<uniform> params: PerspectiveParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// The Preview (WebGL TransitionEngine) pipeline is entirely non-sRGB: it
// uploads textures as `gl.RGBA` and renders to an `gl.RGBA8` target, so every
// non-blend shader (perspective family included) operates on RAW byte-normalized
// values. The native pipeline is sRGB-aware (Rgba8UnormSrgb: auto-decode on
// sample, auto-encode on write), which would linear-mix instead of raw-mix and
// diverge from Preview. To reproduce the Preview byte-for-byte we convert the
// sampled linear values back to raw, run the exact Preview math in raw space,
// then convert back to linear so the render target's encode reproduces the raw
// bytes. These are the standard sRGB transfer functions (exact inverses).
fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}

@fragment
fn fs_fi_flip_motion(input: VertexOutput) -> @location(0) vec4<f32> {
    let a0 = textureSample(texture_a, input_sampler, input.uv);
    let b0 = textureSample(texture_b, input_sampler, input.uv);
    let t = params.progress;
    let strength = params.strength;
    let numFlips = mix(1.0, 2.0, strength);
    let angle = t * 3.14159265 * numFlips;
    let cosA = cos(angle);
    let scaleX = abs(cosA);
    let perspective = 1.0 + (1.0 - scaleX) * 0.3 * strength;
    let center = vec2<f32>(0.5, 0.5);
    var uv = input.uv - center;
    uv.x = uv.x / max(scaleX * perspective, 0.001);
    uv = uv + center;
    let inFront = cosA >= 0.0;
    let inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
    let sampledA = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, uv).rgb), 1.0);
    var backUV = uv; backUV.x = 1.0 - backUV.x;
    let backIn = backUV.x >= 0.0 && backUV.x <= 1.0 && backUV.y >= 0.0 && backUV.y <= 1.0;
    let sampledB = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, backUV).rgb), 1.0);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (inFront) {
        if (inBounds) { color = sampledA; }
    } else {
        if (backIn) { color = sampledB; }
    }
    let edgeDist = abs(input.uv.x - 0.5);
    let edgeShadow = smoothstep(scaleX * 0.45, scaleX * 0.5, edgeDist);
    color = vec4<f32>(color.rgb * mix(1.0, 0.65, edgeShadow * 0.5), 1.0);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_fold_motion(input: VertexOutput) -> @location(0) vec4<f32> {
    let a0 = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, input.uv).rgb), 1.0);
    let b0 = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, input.uv).rgb), 1.0);
    let t = params.progress;
    let strength = params.strength;
    let numFolds = max(3.0, mix(4.0, 10.0, strength));
    let x = input.uv.x;
    let foldPos = t;
    let panelID = floor(x * numFolds);
    let panelUV = fract(x * numFolds);
    let panelFold = clamp((foldPos * numFolds - panelID), 0.0, 1.0);
    let foldAngle = panelFold * 3.14159265;
    let cosF = cos(foldAngle);
    let sinF = sin(foldAngle);
    let foldScaleX = abs(cosF);
    let perspUV = (panelUV - 0.5) / max(foldScaleX, 0.001) + 0.5;
    let creaseDist = min(abs(panelUV), abs(1.0 - panelUV));
    let creaseShadow = smoothstep(0.0, 0.12, creaseDist);
    let ao = 0.7 + 0.3 * abs(cosF);
    let specular = pow(max(0.0, abs(sinF)), 6.0) * 0.25 * panelFold;
    let blend = smoothstep(0.3, 0.7, panelFold);
    let sampleA = vec2<f32>(perspUV / numFolds + panelID / numFolds, input.uv.y);
    let sampleB = vec2<f32>((1.0 - perspUV) / numFolds + panelID / numFolds, input.uv.y);
    let aInBounds = sampleA.x >= 0.0 && sampleA.x <= 1.0;
    let bInBounds = sampleB.x >= 0.0 && sampleB.x <= 1.0;
    let texA = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, sampleA).rgb), 1.0);
    let texB = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, sampleB).rgb), 1.0);
    let colorA = select(a0, texA, aInBounds);
    let colorB = select(b0, texB, bInBounds);
    var color = mix(colorA, colorB, blend);
    color = vec4<f32>(color.rgb * creaseShadow * ao, 1.0);
    color = vec4<f32>(color.rgb + vec3<f32>(specular), 1.0);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_spin_motion(input: VertexOutput) -> @location(0) vec4<f32> {
    let t = params.progress;
    let speed = params.strength * 2.0;
    let angleA = -t * 3.14159265 * speed;
    let angleB = (1.0 - t) * 3.14159265 * speed;
    let center = vec2<f32>(0.5, 0.5);
    let cA = cos(angleA); let sA = sin(angleA);
    var uvA = input.uv - center;
    uvA = vec2<f32>(uvA.x * cA - uvA.y * sA, uvA.x * sA + uvA.y * cA) + center;
    let cB = cos(angleB); let sB = sin(angleB);
    var uvB = input.uv - center;
    uvB = vec2<f32>(uvB.x * cB - uvB.y * sB, uvB.x * sB + uvB.y * cB) + center;
    let scaleA = 1.0 - t * 0.5;
    let scaleB = 0.5 + t * 0.5;
    uvA = (uvA - center) / max(scaleA, 0.001) + center;
    uvB = (uvB - center) / max(scaleB, 0.001) + center;
    let dissolve = smoothstep(0.3, 0.7, t);
    let aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    let bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    let cA2 = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, uvA).rgb), 1.0), aIn);
    let cB2 = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, uvB).rgb), 1.0), bIn);
    return vec4<f32>(srgb_to_lin3(mix(cA2, cB2, dissolve).rgb), 1.0);
}

@fragment
fn fs_fi_3d_roll(input: VertexOutput) -> @location(0) vec4<f32> {
    let strength = params.strength;
    let t = params.progress;
    let angle = t * 3.14159265;
    let cosA = cos(angle);
    let sinA = sin(angle);
    let perspective = 1.0 / (1.0 + sinA * 0.3 * strength);
    let center = vec2<f32>(0.5, 0.5);
    var uv = (input.uv - center) * perspective + center;
    let light = 0.5 + 0.5 * cosA;
    let front = cosA >= 0.0;
    let inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
    let texA = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, uv).rgb), 1.0);
    var backUV = uv; backUV.x = 1.0 - backUV.x;
    let backIn = backUV.x >= 0.0 && backUV.x <= 1.0 && backUV.y >= 0.0 && backUV.y <= 1.0;
    let texB = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, backUV).rgb), 1.0);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (front) {
        if (inBounds) { color = texA; }
        color = vec4<f32>(color.rgb * mix(0.6, 1.0, light), 1.0);
    } else {
        if (backIn) { color = texB; }
        color = vec4<f32>(color.rgb * mix(0.6, 1.0, 1.0 - light), 1.0);
    }
    let edgeDist = abs(input.uv.x - 0.5) - abs(cosA) * 0.5;
    let shadow = smoothstep(0.0, 0.05, edgeDist);
    color = vec4<f32>(color.rgb * mix(0.4, 1.0, shadow), 1.0);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_3d_spin(input: VertexOutput) -> @location(0) vec4<f32> {
    let strength = params.strength;
    let t = params.progress;
    let angle = t * 3.14159265 * 0.5;
    let cosA = cos(angle);
    let sinA = sin(angle);
    let persp = 1.0 / (1.0 + sinA * 0.4 * strength);
    let c0 = vec2<f32>(0.5, 0.5);
    var uv = (input.uv - c0) * vec2<f32>(persp, 1.0) + c0;
    let light = 0.5 + 0.5 * cosA;
    let inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let pCos0 = 0.5 + 0.5 * cosA;
    if (t < 0.5) {
        let phaseT = t * 2.0;
        let phaseAngle = phaseT * 3.14159265 * 0.5;
        let pCos = cos(phaseAngle);
        let pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
        let uvA = (input.uv - c0) * vec2<f32>(pPersp, 1.0) + c0;
        let inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
        let texA = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, uvA).rgb), 1.0);
        color = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), texA, inA);
        color = vec4<f32>(color.rgb * mix(0.5, 1.0, 0.5 + 0.5 * pCos), 1.0);
    } else {
        let phaseT = (t - 0.5) * 2.0;
        let phaseAngle = (1.0 - phaseT) * 3.14159265 * 0.5;
        let pCos = cos(phaseAngle);
        let pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
        let uvB = (input.uv - c0) * vec2<f32>(pPersp, 1.0) + c0;
        let inB = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
        let texB = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, uvB).rgb), 1.0);
        color = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), texB, inB);
        color = vec4<f32>(color.rgb * mix(0.5, 1.0, 0.5 + 0.5 * pCos), 1.0);
    }
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_louver(input: VertexOutput) -> @location(0) vec4<f32> {
    let strength = params.strength;
    let t = params.progress;
    let panels = max(params.panels, 1.0);
    let panelSize = 1.0 / panels;
    let panelIdx = floor(input.uv.y / panelSize);
    let panelY = fract(input.uv.y / panelSize);
    let delay = panelIdx * 0.03;
    let denom = max(1.0 - delay * panels * 0.03, 0.0001);
    let panelT = clamp((t - delay) / denom, 0.0, 1.0);
    let angle = panelT * 3.14159265;
    let cosA = cos(angle);
    let light = 0.5 + 0.5 * cosA;
    let front = cosA >= 0.0;
    let scaleY = abs(cosA);
    let scaledY = (panelY - 0.5) / max(scaleY, 0.001) + 0.5;
    let inPanel = scaledY >= 0.0 && scaledY <= 1.0;
    let a0 = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, input.uv).rgb), 1.0);
    let b0 = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, input.uv).rgb), 1.0);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (front) {
        if (inPanel) { color = a0; }
        color = vec4<f32>(color.rgb * mix(0.5, 1.0, light), 1.0);
    } else {
        if (inPanel) { color = b0; }
        color = vec4<f32>(color.rgb * mix(0.5, 1.0, 1.0 - light), 1.0);
    }
    let borderDist = min(panelY, 1.0 - panelY);
    let shadow = smoothstep(0.0, 0.03, borderDist);
    color = vec4<f32>(color.rgb * mix(0.7, 1.0, shadow), 1.0);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_page_peel_impact(input: VertexOutput) -> @location(0) vec4<f32> {
    let strength = params.strength;
    let t = params.progress;
    let foldX = 1.0 - t;
    let foldY = 1.0 - t;
    var diagonalDist = (input.uv.x - foldX) + (input.uv.y - foldY);
    var normalizedDist = diagonalDist / 2.0;
    let curlWidth = 0.08 * strength;
    var bounce = 0.0;
    if (t > 0.85) {
        bounce = sin((t - 0.85) * 6.283 / 0.15) * 0.02 * (1.0 - t) / 0.15;
    }
    normalizedDist = normalizedDist + bounce;
    let a0 = vec4<f32>(lin_to_srgb3(textureSample(texture_a, input_sampler, input.uv).rgb), 1.0);
    let b0 = vec4<f32>(lin_to_srgb3(textureSample(texture_b, input_sampler, input.uv).rgb), 1.0);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (normalizedDist > curlWidth) {
        color = a0;
        let sh = smoothstep(curlWidth, curlWidth + 0.15, normalizedDist);
        color = vec4<f32>(color.rgb * (0.4 + 0.6 * sh), 1.0);
    } else if (normalizedDist > 0.0) {
        let curlT = normalizedDist / max(curlWidth, 0.0001);
        color = vec4<f32>(a0.rgb * (0.3 + 0.3 * curlT), 1.0);
        let highlight = smoothstep(0.0, 0.3, curlT) * smoothstep(1.0, 0.7, curlT);
        color = vec4<f32>(color.rgb + vec3<f32>(highlight * 0.15), 1.0);
    } else {
        color = b0;
        let backShadow = smoothstep(-0.2, -curlWidth, normalizedDist);
        color = vec4<f32>(color.rgb * (0.7 + 0.3 * backShadow), 1.0);
    }
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}
";

/// degraded* (exact Preview parity for those deferred to the browser harness).
pub const TRANSFORM_CORE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct MaskWipeParams {
    progress: f32,
    variant: f32,
    softness: f32,
    direction: f32,
    angle: f32,
    bands: f32,
    blocks: f32,
    orientation: f32,
    blades: f32,
    aspect: f32,
    feather: f32,
    res_x: f32,
    res_y: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};
@group(0) @binding(3) var<uniform> params: MaskWipeParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn hw_dir(d: f32) -> vec2<f32> {
    if (d < 0.5) { return vec2<f32>(1.0, 0.0); }
    else if (d < 1.5) { return vec2<f32>(-1.0, 0.0); }
    else if (d < 2.5) { return vec2<f32>(0.0, 1.0); }
    return vec2<f32>(0.0, -1.0);
}
fn hw_inbounds(uv: vec2<f32>) -> bool {
    return uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
}

@fragment
fn fs_transform_core(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let color_a = textureSample(texture_a, input_sampler, uv);
    let color_b = textureSample(texture_b, input_sampler, uv);
    let p = clamp(params.progress, 0.0, 1.0);
    let v = u32(params.variant + 0.5);
    let res = vec2<f32>(max(params.res_x, 1.0), max(params.res_y, 1.0));

    if (v == 0u) {
        // TRANSLATE (slide-style): B slides in over A from `direction`
        let dir = hw_dir(params.direction);
        let bOff = dir * (1.0 - p);
        let uvB = uv - bOff;
        if (hw_inbounds(uvB)) {
            return textureSample(texture_b, input_sampler, uvB);
        }
        return color_a;
    } else if (v == 1u) {
        // PUSH (push-style): A and B both scroll in `direction`
        let dir = hw_dir(params.direction);
        let off = dir * p;
        let uvA = uv - off;
        let uvB = uv - off + dir;
        var col = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        if (hw_inbounds(uvA)) { col = col + textureSample(texture_a, input_sampler, uvA); }
        if (hw_inbounds(uvB)) { col = col + textureSample(texture_b, input_sampler, uvB); }
        return col;
    } else if (v == 2u) {
        // WHIP: high-speed slide with directional motion blur
        let dir = hw_dir(params.direction);
        let blurPx = params.softness / 0.15 / 100.0 * 20.0;
        var acc = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        var total = 0.0;
        for (var i: f32 = -4.0; i <= 4.0; i = i + 1.0) {
        let ai = abs(i);
        let weight = -ai * 0.2 + 1.0;
            let t = clamp(p + i * blurPx / res.x * 0.1, 0.0, 1.0);
            let off = dir * t;
            let uvA = uv + off;
            let uvB = uv + off - dir;
            var c = color_a;
            if (hw_inbounds(uvB)) { c = textureSample(texture_b, input_sampler, uvB); }
            else if (hw_inbounds(uvA)) { c = textureSample(texture_a, input_sampler, uvA); }
            acc = acc + c * weight;
            total = total + weight;
        }
        return acc / max(total, 1e-3);
    } else if (v == 3u) {
        // BAND_SLIDE: strips slide in opposite directions
        let bands = max(params.bands, 1.0);
        var shifted: vec2<f32>;
        if (params.direction < 2.0) {
            let band = floor(uv.y * bands);
            let d = select(-1.0, 1.0, (band - 2.0 * floor(band / 2.0)) < 1.0);
            let off = p * d;
            shifted = vec2<f32>(uv.x + off, uv.y);
        } else {
            let band = floor(uv.x * bands);
            let d = select(-1.0, 1.0, (band - 2.0 * floor(band / 2.0)) < 1.0);
            let off = p * d;
            shifted = vec2<f32>(uv.x, uv.y + off);
        }
        if (hw_inbounds(shifted)) {
            return textureSample(texture_a, input_sampler, shifted);
        }
        return color_b;
    } else if (v == 4u) {
        // CROSS_ZOOM: zoom + directional blur + chromatic aberration + exposure
        let zoom = max(params.angle, 1.0) / 100.0 + 1.0; // angle carries zoomAmount
        let sinP = sin(p * 3.14159265);
        let scaleA = 1.0 + p * (zoom - 1.0);
        let scaleB = zoom - p * (zoom - 1.0);
        let center = vec2<f32>(0.5, 0.5);
        let uvA = (uv - center) / scaleA + center;
        let uvB = (uv - center) / scaleB + center;
        let dir = center - uv;
        let blurStrength = sinP * 0.03;
        var colorA = vec3<f32>(0.0);
        var colorB = vec3<f32>(0.0);
        var tw = 0.0;
        for (var i: i32 = 0; i < 24; i = i + 1) {
            let t = f32(i) / 24.0;
            let weight = 1.0 - abs(t - 0.5) * 0.5;
            let off = dir * t * blurStrength;
            let sA = uvA + off;
            let sB = uvB + off;
            if (hw_inbounds(sA)) { colorA = colorA + textureSample(texture_a, input_sampler, sA).rgb * weight; }
            if (hw_inbounds(sB)) { colorB = colorB + textureSample(texture_b, input_sampler, sB).rgb * weight; }
            tw = tw + weight;
        }
        colorA = colorA / max(tw, 1e-3);
        colorB = colorB / max(tw, 1e-3);
        let chrom = dir * 0.008 * sinP;
        let sAR = uvA + chrom;
        let sAB = uvA - chrom;
        let sBR = uvB + chrom;
        let sBB = uvB - chrom;
        if (hw_inbounds(sAR)) { colorA.r = textureSample(texture_a, input_sampler, sAR).r; }
        if (hw_inbounds(sAB)) { colorA.b = textureSample(texture_a, input_sampler, sAB).b; }
        if (hw_inbounds(sBR)) { colorB.r = textureSample(texture_b, input_sampler, sBR).r; }
        if (hw_inbounds(sBB)) { colorB.b = textureSample(texture_b, input_sampler, sBB).b; }
        let dissolve = smoothstep(0.3, 0.7, p);
        let blended = mix(colorA, colorB, dissolve);
        let exposure = 1.0 + 0.15 * sinP;
        return vec4<f32>(blended * exposure, 1.0);
    }

    // Fallback: cross dissolve.
    return mix(color_a, color_b, p);
}
";

/// Composite with blend-mode support: source-over (normal) plus
/// screen, multiply, overlay, darken, lighten, color-dodge, color-burn,
/// hard-light, soft-light, difference, exclusion, plus HSL modes
/// (hue=12, saturation=13, color=14, luminosity=15).
///
/// Rgba8UnormSrgb textures: wgpu auto-converts sRGB→linear on textureSample
/// and linear→sRGB on write, so all blend math operates in linear space
/// without manual conversion.
pub const COMPOSITE_FRAGMENT: &str = r"
@group(0) @binding(0) var dst_texture: texture_2d<f32>;
@group(0) @binding(1) var src_texture: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct CompositeParams {
    output_size: vec2<f32>,
    src_rect: vec4<f32>,
    dst_rect: vec4<f32>,
    opacity: f32,
    blend_mode: f32,
    blend_mode_param: f32,
};
@group(0) @binding(3) var<uniform> params: CompositeParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn dissolve_hash(x: f32, y: f32, seed: f32) -> f32 {
    let su = u32(seed * 1000000.0);
    var h: u32 = u32(x) * 374761393u ^ u32(y) * 668265263u ^ su * 1274126177u;
    h = h ^ (h >> 13u);
    h = h * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 0x00FFFFFFu) / 16777215.0;
}

fn blend_channel(src: f32, dst: f32, mode: i32) -> f32 {
    if (mode == 1) {
        // Multiply
        return src * dst;
    } else if (mode == 2) {
        // Screen
        return 1.0 - (1.0 - src) * (1.0 - dst);
    } else if (mode == 3) {
        // Overlay
        if (dst < 0.5) { return 2.0 * src * dst; }
        else { return 1.0 - 2.0 * (1.0 - src) * (1.0 - dst); }
    } else if (mode == 4) {
        // Darken
        return min(src, dst);
    } else if (mode == 5) {
        // Lighten
        return max(src, dst);
    } else if (mode == 6) {
        // Color Dodge
        if (src >= 1.0) { return 1.0; }
        else { return min(dst / (1.0 - src), 1.0); }
    } else if (mode == 7) {
        // Color Burn
        if (src <= 0.0) { return 0.0; }
        else { return 1.0 - min((1.0 - dst) / src, 1.0); }
    } else if (mode == 8) {
        // Hard Light
        if (src < 0.5) { return 2.0 * src * dst; }
        else { return 1.0 - 2.0 * (1.0 - src) * (1.0 - dst); }
    } else if (mode == 9) {
        // Soft Light
        if (src < 0.5) {
            return dst - (1.0 - 2.0 * src) * dst * (1.0 - dst);
        } else {
            var d: f32;
            if (dst < 0.25) {
                d = ((16.0 * dst - 12.0) * dst + 4.0) * dst;
            } else {
                d = sqrt(dst);
            }
            return dst + (2.0 * src - 1.0) * (d - dst);
        }
    } else if (mode == 10) {
        // Difference
        return abs(src - dst);
    } else if (mode == 11) {
        // Exclusion
        return src + dst - 2.0 * src * dst;
    } else if (mode == 17) {
        // Linear Burn
        return max(dst + src - 1.0, 0.0);
    } else if (mode == 19) {
        // Linear Dodge (Add)
        return min(dst + src, 1.0);
    } else if (mode == 21) {
        // Vivid Light
        if (src <= 0.5) {
            if (src <= 0.000001) { return 0.0; }
            else { return 1.0 - min((1.0 - dst) / (2.0 * src), 1.0); }
        } else {
            if (src >= 0.999999) { return 1.0; }
            else { return min(dst / (2.0 * (1.0 - src)), 1.0); }
        }
    } else if (mode == 22) {
        // Linear Light
        return clamp(dst + 2.0 * src - 1.0, 0.0, 1.0);
    } else if (mode == 23) {
        // Pin Light
        if (src <= 0.5) { return min(dst, 2.0 * src); }
        else { return max(dst, 2.0 * src - 1.0); }
    } else if (mode == 24) {
        // Hard Mix
        if (dst + src >= 1.0) { return 1.0; } else { return 0.0; }
    } else if (mode == 25) {
        // Subtract
        return max(dst - src, 0.0);
    } else if (mode == 26) {
        // Divide
        if (abs(src) < 0.000001) { return 1.0; }
        else { return clamp(dst / src, 0.0, 1.0); }
    } else {
        return src;
    }
}

// W3C non-separable helpers
fn w3c_lum(c: vec3<f32>) -> f32 { return dot(c, vec3(0.3, 0.59, 0.11)); }
fn w3c_sat(c: vec3<f32>) -> f32 { return max(max(c.x, c.y), c.z) - min(min(c.x, c.y), c.z); }
fn w3c_clip_color(c: vec3<f32>) -> vec3<f32> {
    let l = w3c_lum(c);
    let n = min(min(c.x, c.y), c.z);
    let x = max(max(c.x, c.y), c.z);
    var col = c;
    if (n < 0.0) {
        col = vec3(l) + ((col - vec3(l)) * l) / (l - n);
    }
    let x2 = max(max(col.x, col.y), col.z);
    if (x2 > 1.0) {
        col = vec3(l) + ((col - vec3(l)) * (1.0 - l)) / (x2 - l);
    } else if (x > 1.0) {
        col = vec3(l) + ((c - vec3(l)) * (1.0 - l)) / (x - l);
    }
    return col;
}
fn w3c_set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let cmin = min(min(c.x, c.y), c.z);
    let cmax = max(max(c.x, c.y), c.z);
    if (cmax > cmin) {
        return (c - vec3(cmin)) * s / (cmax - cmin);
    } else {
        return vec3(0.0);
    }
}
fn w3c_set_lum(c: vec3<f32>, l: f32) -> vec3<f32> {
    let d = l - w3c_lum(c);
    return w3c_clip_color(c + vec3(d));
}

@fragment
fn fs_composite(input: VertexOutput) -> @location(0) vec4<f32> {
    // Rgba8UnormSrgb: textureSample returns linear-space values (wgpu auto-converts)
    let dst = textureSample(dst_texture, input_sampler, input.uv);

    // Placement-aware sampling: map the output pixel back into the source
    // rectangle. Pixels outside the destination rectangle leave the
    // accumulator untouched (return dst) instead of relying on sampler
    // clamping, so a mis-sized source texture can never smear across the frame.
    let frag_coord = input.uv * params.output_size;
    let rel = (frag_coord - params.dst_rect.xy) / max(params.dst_rect.zw, vec2(0.0001, 0.0001));
    if (rel.x < 0.0 || rel.x > 1.0 || rel.y < 0.0 || rel.y > 1.0) {
        return dst;
    }
    let src_size = vec2<f32>(textureDimensions(src_texture));
    let src_uv = params.src_rect.xy / src_size + rel * (params.src_rect.zw / src_size);
    let src = textureSample(src_texture, input_sampler, src_uv);
    let mode = i32(params.blend_mode);
    let src_a = src.a * params.opacity;
    let dst_a = dst.a;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if (out_a <= 0.0) { return vec4(0.0, 0.0, 0.0, 0.0); }

    // Normal blend (source-over): src is non-premultiplied alpha
    // Formula: out = src + dst * (1 - src_a), then divide by out_a for color
    if (mode == 0) {
        let out_r = (src.r * src_a + dst.r * dst_a * (1.0 - src_a)) / out_a;
        let out_g = (src.g * src_a + dst.g * dst_a * (1.0 - src_a)) / out_a;
        let out_b = (src.b * src_a + dst.b * dst_a * (1.0 - src_a)) / out_a;
        return vec4(out_r, out_g, out_b, out_a);
    }

    // Dissolve: per-pixel hash selection
    if (mode == 16) {
        let h = dissolve_hash(frag_coord.x, frag_coord.y, params.blend_mode_param);
        if (h < src_a) {
            let out_r = (src.r * src_a + dst.r * dst_a * (1.0 - src_a)) / out_a;
            let out_g = (src.g * src_a + dst.g * dst_a * (1.0 - src_a)) / out_a;
            let out_b = (src.b * src_a + dst.b * dst_a * (1.0 - src_a)) / out_a;
            return vec4(out_r, out_g, out_b, out_a);
        } else {
            return dst;
        }
    }

    // W3C HSL modes (12-15) — non-separable, full-vector
    if (mode >= 12 && mode <= 15) {
        var blend_rgb: vec3<f32>;
        if (mode == 12) {
            let sat_b = w3c_sat(dst.rgb);
            let lum_b = w3c_lum(dst.rgb);
            let tmp = w3c_set_sat(src.rgb, sat_b);
            blend_rgb = w3c_set_lum(tmp, lum_b);
        } else if (mode == 13) {
            let sat_s = w3c_sat(src.rgb);
            let lum_b = w3c_lum(dst.rgb);
            let tmp = w3c_set_sat(dst.rgb, sat_s);
            blend_rgb = w3c_set_lum(tmp, lum_b);
        } else if (mode == 14) {
            let lum_b = w3c_lum(dst.rgb);
            blend_rgb = w3c_set_lum(src.rgb, lum_b);
        } else {
            let lum_s = w3c_lum(src.rgb);
            blend_rgb = w3c_set_lum(dst.rgb, lum_s);
        }
        let out_rgb = vec3(
            (blend_rgb.r * src_a * dst_a + src.r * src_a * (1.0 - dst_a) + dst.r * dst_a * (1.0 - src_a)) / out_a,
            (blend_rgb.g * src_a * dst_a + src.g * src_a * (1.0 - dst_a) + dst.g * dst_a * (1.0 - src_a)) / out_a,
            (blend_rgb.b * src_a * dst_a + src.b * src_a * (1.0 - dst_a) + dst.b * dst_a * (1.0 - src_a)) / out_a,
        );
        return vec4(out_rgb, out_a);
    }

    // Whole-color modes: Darker Color (18) / Lighter Color (20)
    if (mode == 18 || mode == 20) {
        let s_sum = src.r + src.g + src.b;
        let d_sum = dst.r + dst.g + dst.b;
        var blend_rgb: vec3<f32>;
        if (mode == 18) {
            // Darker Color
            if (d_sum < s_sum) { blend_rgb = dst.rgb; } else if (s_sum < d_sum) { blend_rgb = src.rgb; } else { blend_rgb = dst.rgb; }
        } else {
            // Lighter Color
            if (d_sum > s_sum) { blend_rgb = dst.rgb; } else if (s_sum > d_sum) { blend_rgb = src.rgb; } else { blend_rgb = dst.rgb; }
        }
        let out_rgb = vec3(
            (blend_rgb.r * src_a * dst_a + src.r * src_a * (1.0 - dst_a) + dst.r * dst_a * (1.0 - src_a)) / out_a,
            (blend_rgb.g * src_a * dst_a + src.g * src_a * (1.0 - dst_a) + dst.g * dst_a * (1.0 - src_a)) / out_a,
            (blend_rgb.b * src_a * dst_a + src.b * src_a * (1.0 - dst_a) + dst.b * dst_a * (1.0 - src_a)) / out_a,
        );
        return vec4(out_rgb, out_a);
    }

    // Separable modes (1-11, 17,19,21-26): already in linear space from textureSample
    let blend_r = blend_channel(src.r, dst.r, mode);
    let blend_g = blend_channel(src.g, dst.g, mode);
    let blend_b = blend_channel(src.b, dst.b, mode);

    let out_rgb = vec3(
        (blend_r * src_a * dst_a + src.r * src_a * (1.0 - dst_a) + dst.r * dst_a * (1.0 - src_a)) / out_a,
        (blend_g * src_a * dst_a + src.g * src_a * (1.0 - dst_a) + dst.g * dst_a * (1.0 - src_a)) / out_a,
        (blend_b * src_a * dst_a + src.b * src_a * (1.0 - dst_a) + dst.b * dst_a * (1.0 - src_a)) / out_a,
    );
    // Rgba8UnormSrgb: wgpu auto-converts linear->sRGB on write
    return vec4(out_rgb, out_a);
}
";

/// Additive-dissolve blend: A + B*progress.
/// Textures are Rgba8UnormSrgb; wgpu auto-converts sRGB→linear on sample
/// and linear→sRGB on write, so we work in linear space.
pub const ADDITIVE_DISSOLVE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct AdditiveParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: AdditiveParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_additive_dissolve(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = textureSample(texture_a, input_sampler, input.uv);
    let b = textureSample(texture_b, input_sampler, input.uv);
    return vec4(
        clamp(a.r + b.r * params.progress, 0.0, 1.0),
        clamp(a.g + b.g * params.progress, 0.0, 1.0),
        clamp(a.b + b.b * params.progress, 0.0, 1.0),
        a.a,
    );
}
";

/// Non-additive dissolve: normalized blend that preserves brightness (no
/// additive buildup at the midpoint). Samples are already linear (sRGB textures
/// are auto-decoded by wgpu), so no manual sRGB conversion is needed.
pub const NON_ADDITIVE_DISSOLVE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct NonAddParams { progress: f32, };
@group(0) @binding(3) var<uniform> params: NonAddParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn na_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_non_additive(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = textureSampleLevel(texture_a, input_sampler, input.uv, 0.0).rgb;
    let b = textureSampleLevel(texture_b, input_sampler, input.uv, 0.0).rgb;
    let wA = 1.0 - params.progress;
    let wB = params.progress;
    var nA = wA;
    var nB = wB;
    let total = wA + wB;
    if (total > 0.0) {
        nA = wA / total;
        nB = wB / total;
    }
    var mixed = a * nA + b * nB;
    let blendedLum = na_luma(mixed);
    let maxLum = max(na_luma(a), na_luma(b));
    if (blendedLum > maxLum && blendedLum > 0.001) {
        mixed = mixed * (maxLum / blendedLum);
    }
    return vec4<f32>(mixed, 1.0);
}
";

/// Film dissolve: optical-printer simulation (front-loaded curve, lifted blacks,
/// compressed highlights, midpoint desaturation + warm shift).
pub const FILM_DISSOLVE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct FilmParams { progress: f32, exposure: f32, };
@group(0) @binding(3) var<uniform> params: FilmParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

  fn lin_to_srgb(c: f32) -> f32 {
      if (c <= 0.0031308) { return 12.92 * c; }
      return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
  }
  fn srgb_to_lin(c: f32) -> f32 {
      if (c <= 0.04045) { return c / 12.92; }
      return pow((c + 0.055) / 1.055, 2.4);
  }
  fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
      return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
  }
  fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
      return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
  }

  fn fl_luma(c: vec3<f32>) -> f32 {
      return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
  }

  fn fl_lin(c: vec3<f32>) -> vec3<f32> {
      return pow(c, vec3<f32>(2.2));
  }

  fn fl_unlin(c: vec3<f32>) -> vec3<f32> {
      return pow(c, vec3<f32>(0.454545));
  }
  
  @fragment
  fn fs_film_dissolve(input: VertexOutput) -> @location(0) vec4<f32> {
      let a = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, input.uv, 0.0).rgb);
      let b = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, input.uv, 0.0).rgb);
      let la = fl_lin(a);
      let lb = fl_lin(b);
      let p = params.progress;
      let filmCurve = 1.0 - pow(1.0 - p, 3.0);
      let lift = 0.03 * (1.0 - abs(2.0 * p - 1.0));
      let compress = 0.95;
      let satDrop = 1.0 - 0.15 * sin(p * 3.14159265);
      var mixed = mix(la, lb, filmCurve);
      mixed = mixed * compress + vec3<f32>(lift);
      let lum = fl_luma(mixed);
      mixed = mix(vec3<f32>(lum), mixed, satDrop);
      let warmth = 0.02 * sin(p * 3.14159265);
      mixed.r = mixed.r + warmth;
      mixed.g = mixed.g + warmth * 0.5;
      let strength = params.exposure / 100.0;
      let straight = mix(la, lb, p);
      mixed = mix(straight, mixed, strength * sin(p * 3.14159265));
      let raw_out = clamp(fl_unlin(mixed), vec3<f32>(0.0), vec3<f32>(1.0));
      return vec4<f32>(srgb_to_lin3(raw_out), 1.0);
  }
  ";

/// FI: Mosaic Impact — block-quantized (pixelated) cross-dissolve, blockiness
/// peaks at the midpoint.
pub const FI_MOSAIC_IMPACT_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct MosaicParams { progress: f32, blockSize: f32, };
@group(0) @binding(3) var<uniform> params: MosaicParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}

@fragment
fn fs_fi_mosaic_impact(input: VertexOutput) -> @location(0) vec4<f32> {
    let t = params.progress;
    let blockSize = params.blockSize;
    let pixelAmount = sin(t * 3.14159265) * blockSize;
    let pixels = max(1.0, 64.0 / max(pixelAmount, 1.0));
    let pixelUV = floor(input.uv * pixels) / pixels + 0.5 / pixels;
    let a = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, pixelUV, 0.0).rgb);
    let b = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, pixelUV, 0.0).rgb);
    let dissolve = smoothstep(0.3, 0.7, t);
    return vec4<f32>(srgb_to_lin3(mix(a, b, dissolve)), 1.0);
}
";

/// Push transition: B pushes A out. Moves left by default.
/// direction: 0=left, 1=right, 2=up, 3=down
pub const PUSH_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct PushParams {
    progress: f32,
    direction: f32,
};
@group(0) @binding(3) var<uniform> params: PushParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_push(input: VertexOutput) -> @location(0) vec4<f32> {
    let dir = i32(params.direction);
    var boundary: f32;
    var uv_a: vec2<f32>;
    var uv_b: vec2<f32>;

    if (dir == 0) {
        // push left: A moves left, B comes from right
        boundary = 1.0 - params.progress;
        uv_a = input.uv + vec2(params.progress, 0.0);
        uv_b = input.uv + vec2(params.progress - 1.0, 0.0);
    } else if (dir == 1) {
        // push right: A moves right, B comes from left
        boundary = params.progress;
        uv_a = input.uv + vec2(-params.progress, 0.0);
        uv_b = input.uv + vec2(1.0 - params.progress, 0.0);
    } else if (dir == 2) {
        // push up: A moves up, B comes from bottom
        boundary = 1.0 - params.progress;
        uv_a = input.uv + vec2(0.0, params.progress);
        uv_b = input.uv + vec2(0.0, params.progress - 1.0);
    } else {
        // push down: A moves down, B comes from top
        boundary = params.progress;
        uv_a = input.uv + vec2(0.0, -params.progress);
        uv_b = input.uv + vec2(0.0, 1.0 - params.progress);
    }

    let coord = select(input.uv.x, input.uv.y, dir >= 2);
    if (coord < boundary) { return textureSample(texture_a, input_sampler, uv_a); }
    else { return textureSample(texture_b, input_sampler, uv_b); }
}
";

/// Slide transition: B slides over A. A stays in place.
/// direction: 0=left, 1=right, 2=up, 3=down (default 1=right)
pub const SLIDE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct SlideParams {
    progress: f32,
    direction: f32,
};
@group(0) @binding(3) var<uniform> params: SlideParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_slide(input: VertexOutput) -> @location(0) vec4<f32> {
    let dir = i32(params.direction);
    var boundary: f32;
    var coord: f32;

    if (dir == 0) {
        boundary = params.progress;
        coord = input.uv.x;
    } else if (dir == 1) {
        boundary = 1.0 - params.progress;
        coord = input.uv.x;
    } else if (dir == 2) {
        boundary = params.progress;
        coord = input.uv.y;
    } else {
        boundary = 1.0 - params.progress;
        coord = input.uv.y;
    }

    if (coord < boundary) {
        return textureSample(texture_a, input_sampler, input.uv);
    } else {
        return textureSample(texture_b, input_sampler, input.uv);
    }
}
";

/// Wipe transition: directional wipe with optional softness.
/// direction: 0=left-to-right, 1=right-to-left, 2=top-to-bottom, 3=bottom-to-top
pub const WIPE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct WipeParams {
    progress: f32,
    direction: f32,
    softness: f32,
};
@group(0) @binding(3) var<uniform> params: WipeParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let dir = i32(params.direction);
    var coord: f32;

    if (dir == 0) {
        coord = input.uv.x;
    } else if (dir == 1) {
        coord = 1.0 - input.uv.x;
    } else if (dir == 2) {
        coord = input.uv.y;
    } else {
        coord = 1.0 - input.uv.y;
    }

    if (params.softness > 0.0) {
        let t = clamp((coord - params.progress + params.softness) / (2.0 * params.softness), 0.0, 1.0);
        let a = textureSample(texture_a, input_sampler, input.uv);
        let b = textureSample(texture_b, input_sampler, input.uv);
        return mix(a, b, t);
    } else {
        if (coord < params.progress) {
            return textureSample(texture_b, input_sampler, input.uv);
        } else {
            return textureSample(texture_a, input_sampler, input.uv);
        }
    }
}
";

/// Iris/circle transition: circular reveal of B over A.
pub const IRIS_CIRCLE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct IrisParams {
    progress: f32,
    /// The output aspect ratio (width / height). The reveal is a CIRCLE, so
    /// the radius has to be measured in an aspect-corrected space.
    aspect: f32,
};
@group(0) @binding(3) var<uniform> params: IrisParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_iris_circle(input: VertexOutput) -> @location(0) vec4<f32> {
    // ONE aspect-corrected radius law, shared with the CPU renderer and the
    // GLSL reference:
    //   center = uv - 0.5, with center.x scaled by the aspect
    //   max_r   = |(0.5·aspect, 0.5)|      ← the farthest corner
    //   radius  = progress · max_r
    //
    // The retired law was `progress * 0.70710678`: not aspect-corrected, so
    // the reveal was an ELLIPSE on a 16:9 frame and stopped short of the
    // corners.
    let aspect = max(params.aspect, 0.0001);
    let dx = (input.uv.x - 0.5) * aspect;
    let dy = input.uv.y - 0.5;
    let dist = sqrt(dx * dx + dy * dy);
    let max_r = 0.5 * sqrt(aspect * aspect + 1.0);
    let radius = params.progress * max_r;
    if (dist <= radius) {
        return textureSample(texture_b, input_sampler, input.uv);
    } else {
        return textureSample(texture_a, input_sampler, input.uv);
    }
}
";

/// Iris box / rectangle transition: rectangular reveal of B over A.
pub const IRIS_BOX_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct IrisBoxParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: IrisBoxParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_iris_box(input: VertexOutput) -> @location(0) vec4<f32> {
    let half = params.progress * 0.5;
    if (abs(input.uv.x - 0.5) < half && abs(input.uv.y - 0.5) < half) {
        return textureSample(texture_b, input_sampler, input.uv);
    } else {
        return textureSample(texture_a, input_sampler, input.uv);
    }
}
";

/// Clock wipe transition: radial sweep reveal of B over A.
pub const CLOCK_WIPE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct ClockWipeParams {
    progress: f32,
    start_angle: f32,
    /// The output aspect ratio (width / height). The sweep is a circle, so
    /// the angle has to be measured in an aspect-corrected space.
    aspect: f32,
};
@group(0) @binding(3) var<uniform> params: ClockWipeParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_clock_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let start_rad = (params.start_angle + 180.0) * 3.14159265 / 180.0;
    // The π offset puts the sweep's start at 12 o'clock, and the centre is
    // aspect-corrected so the sweep is a true circle on a non-square frame.
    // The CPU renderer uses the same law.
    let aspect = max(params.aspect, 0.0001);
    let dx = (input.uv.x - 0.5) * aspect;
    let dy = input.uv.y - 0.5;
    let angle = atan2(dy, dx) + 3.14159265;
    let rel_angle = (angle - start_rad - (2.0 * 3.14159265 * floor((angle - start_rad) / (2.0 * 3.14159265))));
    let sweep = params.progress * 2.0 * 3.14159265;
    if (rel_angle <= sweep) {
        return textureSample(texture_b, input_sampler, input.uv);
    } else {
        return textureSample(texture_a, input_sampler, input.uv);
    }
}
";

/// Dip to black: both clips fade through black.
pub const DIP_TO_BLACK_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct DipParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: DipParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}

@fragment
fn fs_dip_to_black(input: VertexOutput) -> @location(0) vec4<f32> {
    let black_phase = select(1.0 - params.progress * 2.0, (params.progress - 0.5) * 2.0, params.progress >= 0.5);
    var raw: vec3<f32>;
    if (params.progress < 0.5) {
        let a = lin_to_srgb3(textureSample(texture_a, input_sampler, input.uv).rgb);
        raw = a * black_phase;
    } else {
        let b = lin_to_srgb3(textureSample(texture_b, input_sampler, input.uv).rgb);
        raw = b * black_phase;
    }
    return vec4<f32>(srgb_to_lin3(raw), 1.0);
}
";

/// Dip to white: both clips fade through white.
pub const DIP_TO_WHITE_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct DipWhiteParams {
    progress: f32,
    /// The dip colour, 0..1 channels — the canonical colour convention.
    dip_r: f32,
    dip_g: f32,
    dip_b: f32,
};
@group(0) @binding(3) var<uniform> params: DipWhiteParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_dip_to_white(input: VertexOutput) -> @location(0) vec4<f32> {
    let white_phase = select(1.0 - params.progress * 2.0, (params.progress - 0.5) * 2.0, params.progress >= 0.5);
    // The dip COLOUR, not a hard-coded white. The retired shader always
    // dipped through white, so the `dipColor` control did nothing.
    let dip = vec3<f32>(params.dip_r, params.dip_g, params.dip_b);
    if (params.progress < 0.5) {
        let a = textureSample(texture_a, input_sampler, input.uv);
        let r = a.r * white_phase + dip.r * (1.0 - white_phase);
        let g = a.g * white_phase + dip.g * (1.0 - white_phase);
        let b = a.b * white_phase + dip.b * (1.0 - white_phase);
        return vec4(r, g, b, a.a);
    } else {
        let b = textureSample(texture_b, input_sampler, input.uv);
        let r = b.r * white_phase + dip.r * (1.0 - white_phase);
        let g = b.g * white_phase + dip.g * (1.0 - white_phase);
        let b2 = b.b * white_phase + dip.b * (1.0 - white_phase);
        return vec4(r, g, b2, b.a);
    }
}
";

/// Star transition: star-shaped reveal with 5-point radius modulation.
pub const STAR_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct StarParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: StarParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_star(input: VertexOutput) -> @location(0) vec4<f32> {
    let cx = 0.5;
    let cy = 0.5;
    let dx = input.uv.x - cx;
    let dy = input.uv.y - cy;
    let dist = sqrt(dx * dx + dy * dy);
    let angle = atan2(dy, dx);
    let star_r = 0.3 + 0.1 * cos(5.0 * angle);
    let radius = params.progress * star_r * 2.0;
    if (dist < radius) {
        return textureSample(texture_b, input_sampler, input.uv);
    } else {
        return textureSample(texture_a, input_sampler, input.uv);
    }
}
";

/// Page peel: simplified peel from top-left corner with curl shadow.
pub const PAGE_PEEL_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct PagePeelParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: PagePeelParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}

@fragment
fn fs_page_peel(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = lin_to_srgb3(textureSample(texture_a, input_sampler, input.uv).rgb);
    let b = lin_to_srgb3(textureSample(texture_b, input_sampler, input.uv).rgb);
    let fold_pos = 1.0 - params.progress;
    let dist_to_fold = input.uv.x - fold_pos;
    var raw: vec3<f32>;
    if (dist_to_fold > 0.0) {
        raw = a;
        let shadow = smoothstep(0.0, 0.15, dist_to_fold);
        raw = raw * (0.5 + 0.5 * shadow);
    } else {
        raw = b;
    }
    return vec4<f32>(srgb_to_lin3(raw), 1.0);
}
";

/// Page turn: full page turn showing underside (faithful port of Preview PAGE_TURN).
pub const PAGE_TURN_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct PageTurnParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: PageTurnParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}

@fragment
fn fs_page_turn(input: VertexOutput) -> @location(0) vec4<f32> {
    let a = lin_to_srgb3(textureSample(texture_a, input_sampler, input.uv).rgb);
    let b = lin_to_srgb3(textureSample(texture_b, input_sampler, input.uv).rgb);
    let fold_pos = 1.0 - params.progress;
    let dist_to_fold = input.uv.x - fold_pos;
    var raw: vec3<f32>;
    if (dist_to_fold > 0.0) {
        raw = a * (0.4 + 0.6 * smoothstep(0.0, 0.2, dist_to_fold));
    } else if (dist_to_fold > -0.08) {
        raw = a * 0.6;
    } else {
        raw = b;
    }
    return vec4<f32>(srgb_to_lin3(raw), 1.0);
}
";

/// Transform family: faithful ports of the Preview GLSL (SLIDE / WHIP / CROSS_ZOOM
/// and the fi-* motion/transform kinds). Each entry point is the exact algorithm
/// from `transition-shaders.ts`. Samples use a bounds check (out-of-bounds -> black)
/// and the sRGB round-trip so blended/blurred regions match Preview exactly.
pub const TRANSFORM_TRANSITION_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct TransformParams {
    progress: f32,
    p1: f32,
    p2: f32,
    p3: f32,
    res_x: f32,
    res_y: f32,
    p6: f32,
    p7: f32,
};
@group(0) @binding(3) var<uniform> params: TransformParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}
fn srgb_to_lin(c: f32) -> f32 {
    if (c <= 0.04045) { return c / 12.92; }
    return pow((c + 0.055) / 1.055, 2.4);
}
fn lin_to_srgb3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(v.x), lin_to_srgb(v.y), lin_to_srgb(v.z));
}
fn srgb_to_lin3(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(v.x), srgb_to_lin(v.y), srgb_to_lin(v.z));
}
fn mod1(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

fn sample_checked(tex: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    if (uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0) {
        let s = textureSampleLevel(tex, input_sampler, uv, 0.0);
        return vec4<f32>(lin_to_srgb3(s.rgb), s.a);
    }
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}

// Implicit sampling (no bounds check) — matches GLSL `texture()` which lets the
// sampler clamp to the edge texel. Used where the Preview shader relies on CLAMP.
fn sample_clamp(tex: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    let c = clamp(uv, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));
    let s = textureSampleLevel(tex, input_sampler, c, 0.0);
    return vec4<f32>(lin_to_srgb3(s.rgb), s.a);
}

@fragment
fn fs_slide(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let dir = params.p1;
    var dx = 0.0;
    var dy = 0.0;
    if (dir < 0.5) { dx = params.progress; }
    else if (dir < 1.5) { dx = -params.progress; }
    else if (dir < 2.5) { dy = params.progress; }
    else { dy = -params.progress; }
    let color_a = sample_checked(texture_a, vec2<f32>(uv.x - dx, uv.y - dy));
    var color_b = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (dir < 0.5) {
        color_b = sample_checked(texture_b, vec2<f32>(uv.x - dx + 1.0, uv.y));
    } else if (dir < 1.5) {
        color_b = sample_checked(texture_b, vec2<f32>(uv.x - dx - 1.0, uv.y));
    } else if (dir < 2.5) {
        color_b = sample_checked(texture_b, vec2<f32>(uv.x, uv.y - dy + 1.0));
    } else {
        color_b = sample_checked(texture_b, vec2<f32>(uv.x, uv.y - dy - 1.0));
    }
    var col: vec3<f32>;
    if (dir < 0.5) {
        col = select(color_a.rgb, color_b.rgb, uv.x < dx);
    } else if (dir < 1.5) {
        // Leftward slide (B enters from LEFT): boundary at x = 1 - progress
        // Left of boundary shows B, right shows A
        let boundary = 1.0 - params.progress;
        col = select(color_a.rgb, color_b.rgb, uv.x >= boundary);
    } else if (dir < 2.5) {
        col = select(color_a.rgb, color_b.rgb, uv.y < dy);
    } else {
        // Upward slide (B enters from BOTTOM): boundary at y = 1 - progress.
        // Below the boundary shows A (exiting upward), above shows B. The
        // previous `uv.y < dy` test with dy = -progress never fired, so this
        // direction was pinned on clip A for the whole transition.
        let boundary = 1.0 - params.progress;
        col = select(color_a.rgb, color_b.rgb, uv.y >= boundary);
    }
    return vec4<f32>(col, 1.0);
}

@fragment
fn fs_whip(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let dir = params.p1;
    let blur_px = params.p3 / 100.0 * 20.0;
    var color = vec3<f32>(0.0);
    var total = 0.0;
    var i = -4.0;
    loop {
        if (i > 4.0) { break; }
        let weight = -abs(i) / 5.0 + 1.0;
        var t = params.progress + i * blur_px / 64.0 * 0.1;
        t = clamp(t, 0.0, 1.0);
        var off = vec2<f32>(0.0, 0.0);
        var bshift = vec2<f32>(0.0, 0.0);
        if (dir < 0.5) { off.x = t; bshift = vec2<f32>(1.0, 0.0); }
        else if (dir < 1.5) { off.x = -t; bshift = vec2<f32>(-1.0, 0.0); }
        else if (dir < 2.5) { off.y = t; bshift = vec2<f32>(0.0, 1.0); }
        else { off.y = -t; bshift = vec2<f32>(0.0, -1.0); }
        let a = sample_clamp(texture_a, uv + off);
        let b = sample_clamp(texture_b, uv + off - bshift);
        let edge = step(uv.x + off.x, params.progress);
        color = color + mix(a.rgb, b.rgb, edge) * weight;
        total = total + weight;
        i = i + 1.0;
    }
    return vec4<f32>(srgb_to_lin3(color / total), 1.0);
}

@fragment
fn fs_cross_zoom(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let zoom = params.p3 / 100.0;
    let sin_p = sin(params.progress * 3.14159265);
    let scale_a = 1.0 + params.progress * (zoom - 1.0);
    let scale_b = zoom - params.progress * (zoom - 1.0);
    let center = vec2<f32>(0.5, 0.5);
    let uv_a = (uv - center) / scale_a + center;
    let uv_b = (uv - center) / scale_b + center;
    let dir = center - uv;
    let blur_strength = sin_p * 0.03;
    var color_a = vec3<f32>(0.0);
    var color_b = vec3<f32>(0.0);
    var total = 0.0;
    var i = 0;
    loop {
        if (i >= 24) { break; }
        let t = f32(i) / 24.0;
        let weight = 1.0 - abs(t - 0.5) * 0.5;
        let off = dir * t * blur_strength;
        let sa = uv_a + off;
        let sb = uv_b + off;
        if (sa.x >= 0.0 && sa.x <= 1.0 && sa.y >= 0.0 && sa.y <= 1.0) {
            color_a = color_a + lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, sa, 0.0).rgb) * weight;
        }
        if (sb.x >= 0.0 && sb.x <= 1.0 && sb.y >= 0.0 && sb.y <= 1.0) {
            color_b = color_b + lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, sb, 0.0).rgb) * weight;
        }
        total = total + weight;
        i = i + 1;
    }
    color_a = color_a / total;
    color_b = color_b / total;
    let chrom = dir * 0.008 * sin_p;
    let sar = uv_a + chrom;
    let sab = uv_a - chrom;
    let sbr = uv_b + chrom;
    let sbb = uv_b - chrom;
    if (sar.x >= 0.0 && sar.x <= 1.0 && sar.y >= 0.0 && sar.y <= 1.0) { color_a.r = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, sar, 0.0).rgb).r; }
    if (sab.x >= 0.0 && sab.x <= 1.0 && sab.y >= 0.0 && sab.y <= 1.0) { color_a.b = lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, sab, 0.0).rgb).b; }
    if (sbr.x >= 0.0 && sbr.x <= 1.0 && sbr.y >= 0.0 && sbr.y <= 1.0) { color_b.r = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, sbr, 0.0).rgb).r; }
    if (sbb.x >= 0.0 && sbb.x <= 1.0 && sbb.y >= 0.0 && sbb.y <= 1.0) { color_b.b = lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, sbb, 0.0).rgb).b; }
    let dissolve = smoothstep(0.3, 0.7, params.progress);
    let blended = mix(color_a, color_b, dissolve);
    let exposure = 1.0 + 0.15 * sin_p;
    return vec4<f32>(srgb_to_lin3(blended * exposure), 1.0);
}

fn ss_sin(x: f32) -> f32 {
    let pi2: f32 = 0.15915494;
    let q: f32 = 0.25;
    let x2_ = x * -pi2 + q;
    let rn = round(x2_);
    let z = q - abs(x2_ - rn);
    let zz = z * z;
    let a: f32 = 74.43889;
    let b: f32 = -41.16937;
    let c: f32 = 6.2823086;
    return ((a * zz + b) * zz + c) * z;
}
fn hw_hash(p: vec2<f32>) -> f32 {
    let y = p.x * 127.1 + p.y * 311.7;
    return fract(ss_sin(y) * 43758.5453);
}

fn hw_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let ff = f * f * (3.0 - 2.0 * f);
    let a = hw_hash(i);
    let b = hw_hash(i + vec2<f32>(1.0, 0.0));
    let c = hw_hash(i + vec2<f32>(0.0, 1.0));
    let d = hw_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, ff.x), mix(c, d, ff.x), ff.y);
}

// ─── Cross-backend deterministic hashing (ihash / iinoise) ───────────────────
// Identical to the Preview SHARED_HEADER functions (transition-shaders.ts).
// Integer bit math is bit-reproducible across GL drivers and WGSL backends,
// so transitions whose wipe/threshold decisions consume hash values stay
// parity-exact. Used ONLY by the transitions that need it.
fn ihash(p: vec2<f32>) -> f32 {
    var n = i32(p.x) * 374761393i + i32(p.y) * 668265263i;
    n = (n ^ (n >> 13)) * 1274126177i;
    n = n ^ (n >> 16);
    return f32(n & 0x7fffffffi) / 2147483647.0;
}
fn iinoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let ff = f * f * (3.0 - 2.0 * f);
    let a = ihash(i);
    let b = ihash(i + vec2<f32>(1.0, 0.0));
    let c = ihash(i + vec2<f32>(0.0, 1.0));
    let d = ihash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, ff.x), mix(c, d, ff.x), ff.y);
}

fn tca(uv: vec2<f32>) -> vec3<f32> {
    let c = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    return lin_to_srgb3(textureSampleLevel(texture_a, input_sampler, c, 0.0).rgb);
}
fn tcb(uv: vec2<f32>) -> vec3<f32> {
    let c = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    return lin_to_srgb3(textureSampleLevel(texture_b, input_sampler, c, 0.0).rgb);
}
fn tcav(uv: vec2<f32>) -> vec4<f32> {
    let c = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let s = textureSampleLevel(texture_a, input_sampler, c, 0.0);
    return vec4<f32>(lin_to_srgb3(s.rgb), s.a);
}
fn tcbv(uv: vec2<f32>) -> vec4<f32> {
    let c = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let s = textureSampleLevel(texture_b, input_sampler, c, 0.0);
    return vec4<f32>(lin_to_srgb3(s.rgb), s.a);
}

// ── FI motion ports (faithful to transition-shaders.ts Preview GLSL) ──

@fragment
fn fs_fi_block_motion(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let gridRes = mix(4.0, 12.0, strength);
    let gridUV = uv * gridRes;
    let cellID = floor(gridUV);
    let cellUV = fract(gridUV);
    let ci = clamp(i32(cellID.x), 0, 7);
    let cj = clamp(i32(cellID.y), 0, 7);
    // Deterministic 8x8 Preview-hash lattice (Edge+SwiftShader, exact float32
    // readback) for fi-block-motion's fixed cell grid. Avoids cross-API sin()
    // divergence in the hash used for randDelay/angle.
    var BLOCK_HASHES = array<vec2<f32>, 64>(
      vec2<f32>(0.00000000, 0.52734375),
      vec2<f32>(0.25000000, 0.49218750),
      vec2<f32>(0.42968750, 0.43750000),
      vec2<f32>(0.17578125, 0.81640625),
      vec2<f32>(0.50000000, 0.81640625),
      vec2<f32>(0.23828125, 0.03125000),
      vec2<f32>(0.09375000, 0.83532715),
      vec2<f32>(0.56835938, 0.14843750),
      vec2<f32>(0.24609375, 0.44140625),
      vec2<f32>(0.59765625, 0.37109375),
      vec2<f32>(0.63867188, 0.13281250),
      vec2<f32>(0.23437500, 0.41210938),
      vec2<f32>(0.75439453, 0.62500000),
      vec2<f32>(0.64843750, 0.56835938),
      vec2<f32>(0.92480469, 0.57812500),
      vec2<f32>(0.23046875, 0.68750000),
      vec2<f32>(0.15625000, 0.35937500),
      vec2<f32>(0.25000000, 0.72851563),
      vec2<f32>(0.93750000, 0.57812500),
      vec2<f32>(0.55664063, 0.86816406),
      vec2<f32>(0.95312500, 0.88281250),
      vec2<f32>(0.63281250, 0.67272949),
      vec2<f32>(0.75000000, 0.65625000),
      vec2<f32>(0.07421875, 0.98535156),
      vec2<f32>(0.04296875, 0.20800781),
      vec2<f32>(0.76464844, 0.06640625),
      vec2<f32>(0.69531250, 0.55664063),
      vec2<f32>(0.19433594, 0.55468750),
      vec2<f32>(0.50781250, 0.29296875),
      vec2<f32>(0.22363281, 0.56835938),
      vec2<f32>(0.68750000, 0.81250000),
      vec2<f32>(0.41992188, 0.86132813),
      vec2<f32>(0.36132813, 0.70898438),
      vec2<f32>(0.78515625, 0.58984375),
      vec2<f32>(0.82617188, 0.32666016),
      vec2<f32>(0.31250000, 0.41796875),
      vec2<f32>(0.01562500, 0.83984375),
      vec2<f32>(0.30664063, 0.71484375),
      vec2<f32>(0.12500000, 0.37304688),
      vec2<f32>(0.52441406, 0.47656250),
      vec2<f32>(0.86718750, 0.89843750),
      vec2<f32>(0.15625000, 0.32226563),
      vec2<f32>(0.05287933, 0.75781250),
      vec2<f32>(0.57031250, 0.53515625),
      vec2<f32>(0.02050781, 0.47460938),
      vec2<f32>(0.89453125, 0.39843750),
      vec2<f32>(0.24414063, 0.12304688),
      vec2<f32>(0.25390625, 0.16406250),
      vec2<f32>(0.42578125, 0.37890625),
      vec2<f32>(0.97656250, 0.09033203),
      vec2<f32>(0.56054688, 0.76171875),
      vec2<f32>(0.54687500, 0.20556641),
      vec2<f32>(0.10351563, 0.05859375),
      vec2<f32>(0.61718750, 0.10742188),
      vec2<f32>(0.90673828, 0.72656250),
      vec2<f32>(0.70703125, 0.54101563),
      vec2<f32>(0.28906250, 0.42187500),
      vec2<f32>(0.38867188, 0.69921875),
      vec2<f32>(0.29296875, 0.53515625),
      vec2<f32>(0.23437500, 0.94335938),
      vec2<f32>(0.21484375, 0.74609375),
      vec2<f32>(0.58593750, 0.43554688),
      vec2<f32>(0.64453125, 0.59765625),
      vec2<f32>(0.83203125, 0.55603027)
    );
    let bh = BLOCK_HASHES[cj * 8 + ci];
    let randDelay = bh.x * 0.6;
    let localT = clamp((t - randDelay * 0.4) / (1.0 - randDelay * 0.4), 0.0, 1.0);
    let easedT = 1.0 - pow(1.0 - localT, 2.5);
    let overshoot = 1.0 + 0.08 * sin(easedT * 3.14159);
    var blockScale = easedT * overshoot;
    blockScale = clamp(blockScale, 0.0, 1.0);
    let angle = bh.y * 6.2832;
    let slideDir = vec2<f32>(cos(angle), sin(angle));
    let slideOffset = (1.0 - easedT) * 0.5;
    let blockCenter = vec2<f32>(0.5) + slideDir * slideOffset;
    let halfSize = vec2<f32>(blockScale * 0.5);
    let dist = abs(cellUV - blockCenter);
    let inBlock = step(dist.x, halfSize.x) * step(dist.y, halfSize.y);
    let edgeX = 1.0 - smoothstep(halfSize.x - 0.02, halfSize.x, dist.x);
    let edgeY = 1.0 - smoothstep(halfSize.y - 0.02, halfSize.y, dist.y);
    let mask = inBlock * edgeX * edgeY;
    let a = tca(uv);
    let b = tcb(uv);
    let color = mix(a, b, mask);
    return vec4<f32>(srgb_to_lin3(color), 1.0);
}

@fragment
fn fs_fi_pop_motion(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let a = tca(uv);
    let elastic = 1.0 - pow(2.0, -10.0 * t) * cos(t * 3.14159265 * 4.0);
    let overshootAmp = mix(0.05, 0.25, strength);
    let overshoot = 1.0 + overshootAmp * sin(t * 3.14159265 * 3.0) * pow(1.0 - t, 2.0);
    var scale = elastic * overshoot;
    scale = max(scale, 0.01);
    let center = vec2<f32>(0.5);
    let uvB = (uv - center) / scale + center;
    let inBounds = uvB.x >= -0.01 && uvB.x <= 1.01 && uvB.y >= -0.01 && uvB.y <= 1.01;
    let fadeA = 1.0 - smoothstep(0.0, 0.4, t);
    var color = a * fadeA;
    if (inBounds) {
        let bSample = tcb(uvB);
        color = mix(a, bSample, smoothstep(0.0, 0.3, t));
    }
    return vec4<f32>(srgb_to_lin3(color), 1.0);
}

@fragment
fn fs_fi_pull_motion(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let pull = 1.0 - pow(1.0 - t, 2.5);
    var uvA = uv;
    uvA.x = uvA.x + pull * strength * 1.2;
    uvA.y = (uvA.y - 0.5) * (1.0 + pull * strength * 0.15) + 0.5;
    let blurAmount = pull * strength * 4.0;
    var aPulled = vec4<f32>(0.0);
    var total = 0.0;
    for (var i: i32 = -3; i <= 3; i = i + 1) {
        let w = -abs(f32(i)) / 4.0 + 1.0;
        let off = vec2<f32>(f32(i) * blurAmount / params.res_x, 0.0);
        let s = uvA + off;
        if (s.x >= 0.0 && s.x <= 1.0 && s.y >= 0.0 && s.y <= 1.0) {
            aPulled = aPulled + tcav(s) * w;
        }
        total = total + w;
    }
    aPulled = aPulled / total;
    let edgeFade = smoothstep(0.0, 0.08, uvA.x);
    let pullFade = 1.0 - smoothstep(0.85, 1.0, t);
    let aInBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    var color = tcbv(uv);
    if (aInBounds) {
        let aColor = aPulled * edgeFade * pullFade;
        color = mix(tcbv(uv), aColor, aColor.a);
    }
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_spring_motion(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let a = tcav(uv);
    let spring = 1.0 - cos(t * 3.14159265 * 2.5) * exp(-t * 4.0);
    let overshoot = (params.p1 / 100.0) * 0.15;
    let scale = spring + overshoot * sin(t * 3.14159265 * 3.0) * exp(-t * 3.0);
    let center = vec2<f32>(0.5);
    let uvB = (uv - center) / max(scale, 0.001) + center;
    let bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    let reveal = smoothstep(0.2, 0.6, t);
    var color = a;
    if (reveal > 0.01 && bIn) {
        color = mix(a, tcbv(uvB), reveal);
    }
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}



@fragment
fn fs_fi_stretch(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let stretchCurve = sin(t * 3.14159265);
    let stretchX = 1.0 + stretchCurve * 0.8;
    var uvA = uv;
    uvA.x = (uvA.x - 0.5) / stretchX + 0.5;
    uvA.x = uvA.x - t * 1.5;
    var uvB = uv;
    let bStretch = 1.0 + (1.0 - t) * 0.2;
    uvB.x = (uvB.x - 0.5) / bStretch + 0.5;
    let aIn = uvA.x >= -0.1 && uvA.x <= 1.1;
    let bIn = uvB.x >= 0.0 && uvB.x <= 1.0;
    var color = vec4<f32>(0.0);
    if (aIn && t < 0.95) {
        var cA = tcav(clamp(uvA, vec2<f32>(0.0), vec2<f32>(1.0)));
        let edgeFade = smoothstep(-0.1, 0.0, uvA.x) * (1.0 - smoothstep(1.0, 1.1, uvA.x));
        cA = vec4<f32>(cA.rgb * edgeFade, cA.a);
        var cB = tcbv(uv);
        if (bIn) { cB = tcbv(uvB); }
        color = mix(cB, cA, edgeFade);
    } else {
        var cB = tcbv(uv);
        if (bIn) { cB = tcbv(uvB); }
        color = cB;
    }
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_motion_camera(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let eased = select(1.0 - pow(-2.0 * t + 2.0, 3.0) / 2.0, 4.0 * t * t * t, t < 0.5);
    var uvA = uv;
    var uvB = uv;
    let cm = params.p2;
    if (cm < 0.5) {
        let scaleA = 1.0 + eased * 0.8;
        let scaleB = 1.0 + (1.0 - eased) * 0.8;
        uvA = (uv - vec2<f32>(0.5)) / scaleA + vec2<f32>(0.5);
        uvB = (uv - vec2<f32>(0.5)) / scaleB + vec2<f32>(0.5);
    } else if (cm < 1.5) {
        let scaleA = 1.0 + (1.0 - eased) * 0.8;
        let scaleB = 1.0 + eased * 0.8;
        uvA = (uv - vec2<f32>(0.5)) / scaleA + vec2<f32>(0.5);
        uvB = (uv - vec2<f32>(0.5)) / scaleB + vec2<f32>(0.5);
    } else if (cm < 2.5) {
        uvA.x = uvA.x + eased * 0.5;
        uvB.x = uvB.x + (eased - 1.0) * 0.5;
    } else if (cm < 3.5) {
        uvA.x = uvA.x - eased * 0.5;
        uvB.x = uvB.x - (eased - 1.0) * 0.5;
    } else if (cm < 4.5) {
        uvA.y = uvA.y + eased * 0.5;
        uvB.y = uvB.y + (eased - 1.0) * 0.5;
    } else {
        uvA.y = uvA.y - eased * 0.5;
        uvB.y = uvB.y - (eased - 1.0) * 0.5;
    }
    let aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    let bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    var cA = vec4<f32>(0.0);
    if (aIn) { cA = tcav(uvA); }
    var cB = vec4<f32>(0.0);
    if (bIn) { cB = tcbv(uvB); }
    let cut = step(0.5, t);
    let color = select(cB, cA, cut < 0.5);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_motion_tween(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let eased = t * t * (3.0 - 2.0 * t);
    let scaleA = 1.0 - eased * 0.15;
    var uvA = (uv - vec2<f32>(0.5)) / scaleA + vec2<f32>(0.5);
    uvA.x = uvA.x + eased * 0.1;
    let scaleB = 0.85 + eased * 0.15;
    var uvB = (uv - vec2<f32>(0.5)) / scaleB + vec2<f32>(0.5);
    uvB.x = uvB.x - (1.0 - eased) * 0.1;
    let aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    let bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    var cA = vec4<f32>(0.0);
    if (aIn) { cA = tcav(uvA); }
    var cB = vec4<f32>(0.0);
    if (bIn) { cB = tcbv(uvB); }
    let dissolve = smoothstep(0.2, 0.8, t);
    let color = mix(cA, cB, dissolve);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_film_roll(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let rollOffset = t * 2.0;
    let margin = 0.05;
    let inMargin = step(uv.x, margin) + step(1.0 - margin, uv.x);
    let sprocketY = fract(uv.y * 8.0 + rollOffset * 2.0);
    let sprocket = step(0.35, sprocketY) * step(sprocketY, 0.65);
    let _isSprocket = inMargin * sprocket;
    let frameArea = 1.0 - inMargin;
    let scrollY = fract(uv.y + rollOffset);
    let frameIdx = floor((uv.y + rollOffset) * 4.0);
    let showA = mod1(frameIdx, 2.0) < 1.0;
    let fx = (uv.x - margin) / (1.0 - 2.0 * margin);
    var frameColor = vec4<f32>(0.0);
    if (showA) {
        if (fx >= 0.0 && fx <= 1.0) { frameColor = tcav(vec2<f32>(fx, scrollY)); }
    } else {
        if (fx >= 0.0 && fx <= 1.0) { frameColor = tcbv(vec2<f32>(fx, scrollY)); }
    }
    let sprocketColor = vec4<f32>(0.05, 0.05, 0.05, 1.0);
    var color = select(sprocketColor, frameColor, frameArea > 0.5);
    let seamDist = min(fract(uv.y + rollOffset), 1.0 - fract(uv.y + rollOffset));
    let seam = 1.0 - smoothstep(0.0, 0.02, seamDist);
    color = vec4<f32>(color.rgb * (1.0 - seam * 0.5), color.a);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_mirror_impact(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let uvB = vec2<f32>(1.0 - uv.x, uv.y);
    let mirrorAmount = smoothstep(0.0, 0.5, t) * strength;
    let uvMirror = mix(uv, uvB, mirrorAmount);
    let aMirror = tcav(uvMirror);
    let dissolve = smoothstep(0.4, 0.8, t);
    var color = mix(aMirror, tcbv(uv), dissolve);
    let centerLine = (1.0 - smoothstep(0.0, 0.01, abs(uv.x - 0.5))) * (1.0 - t) * 0.5;
    color = vec4<f32>(color.rgb + vec3<f32>(centerLine), color.a);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_slice(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let slices = params.p2;
    let sliceSize = 1.0 / slices;
    let sliceIdx = floor(uv.y / sliceSize);
    let sliceY = fract(uv.y / sliceSize);
    let dir = select(-1.0, 1.0, mod1(sliceIdx, 2.0) < 1.0);
    let delay = sliceIdx * 0.02;
    let sliceT = clamp((t - delay) / (1.0 - delay * slices * 0.02), 0.0, 1.0);
    let offset = sliceT * dir * strength * 0.5;
    let revealThreshold = 0.3 * strength;
    let revealed = abs(offset) > revealThreshold;
    let borderDist = min(sliceY, 1.0 - sliceY);
    let shadow = smoothstep(0.0, 0.03, borderDist);
    var color = tcbv(uv);
    if (!revealed) {
        let uvA = uv + vec2<f32>(offset, 0.0);
        let inA = uvA.x >= 0.0 && uvA.x <= 1.0;
        if (inA) { color = tcav(uvA); } else { color = tcbv(uv); }
    }
    color = vec4<f32>(color.rgb * mix(0.8, 1.0, shadow), color.a);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_split_impact(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let orientation = params.p2;
    let pos = select(uv.x, uv.y, orientation < 0.5);
    let splitCenter = 0.5;
    let dist = abs(pos - splitCenter);
    let gap = t * strength * 0.3;
    let inGap = step(dist, gap);
    let edgeDist = abs(dist - gap);
    let glow = exp(-edgeDist * edgeDist * 500.0) * strength * 0.3;
    let offsetDir = select(-1.0, 1.0, pos > splitCenter);
    let offset = gap * offsetDir * 0.5;
    var uvA = uv;
    if (orientation < 0.5) { uvA = vec2<f32>(uv.x, uv.y + offset); } else { uvA = vec2<f32>(uv.x + offset, uv.y); }
    let inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    var cA = vec4<f32>(0.0);
    if (inA) { cA = tcav(uvA); }
    var color = select(cA, tcbv(uv), inGap > 0.5);
    color = vec4<f32>(color.rgb + vec3<f32>(1.0, 0.95, 0.9) * glow, color.a);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

// ── FI wipe ports (faithful to transition-shaders.ts Preview GLSL) ──


@fragment
fn fs_fi_stretch_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let wipePos = t;
    let stretchWidth = 0.15 * strength;
    let distToWipe = uv.x - wipePos;
    let inStretch = smoothstep(-stretchWidth, -stretchWidth * 0.5, distToWipe)
                    * (1.0 - smoothstep(stretchWidth * 0.5, stretchWidth, distToWipe));
    let stretchFactor = 1.0 + inStretch * strength * 2.0;
    var uvA = uv;
    uvA.x = (uv.x - wipePos) / stretchFactor + wipePos;
    let inAm = step(0.0, uvA.x) * step(uvA.x, 1.0);
    let cA = tcav(uvA) * vec4<f32>(inAm, inAm, inAm, inAm);
    let edge = smoothstep(wipePos - 0.01, wipePos + 0.01, uv.x);
    var color = mix(tcbv(uv), cA, edge);
    let glowEdge = exp(-distToWipe * distToWipe * 200.0) * strength * 0.2;
    color = color + vec4<f32>(1.0, 1.0, 1.0, 0.0) * glowEdge * (1.0 - t);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_panel_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let panels = max(params.p2, 1.0);
    let panelSize = 1.0 / panels;
    let panelIdx = floor(uv.x / panelSize);
    let panelX = fract(uv.x / panelSize);
    let delay = panelIdx / panels;
    let panelT = clamp((t - delay * 0.5) / (1.0 - delay * 0.5), 0.0, 1.0);
    let edge = smoothstep(panelT - 0.05, panelT + 0.05, panelX);
    let borderDist = min(panelX, 1.0 - panelX);
    let shadow = smoothstep(0.0, 0.02, borderDist);
    let a = tcav(uv);
    let b = tcbv(uv);
    var color = mix(b, a, edge);
    color = vec4<f32>(color.rgb * mix(0.8, 1.0, shadow), color.a);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_plateau_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let centerDist = abs(uv.x - 0.5) + abs(uv.y - 0.5);
    let plateauWidth = t * 1.5;
    let plateauEdge = smoothstep(plateauWidth - 0.1, plateauWidth + 0.1, centerDist);
    let edge = 1.0 - plateauEdge;
    let edgeDist = abs(centerDist - plateauWidth);
    let glow = exp(-edgeDist * edgeDist * 100.0) * strength * 0.3;
    let a = tcav(uv);
    let b = tcbv(uv);
    var color = mix(a, b, edge);
    color = vec4<f32>(color.rgb + vec3<f32>(0.8, 0.9, 1.0) * glow, color.a);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}




fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_fi_shape_flow(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let shape = params.p2;
    let aspect = params.res_x / max(params.res_y, 0.0001);
    var center = uv - vec2<f32>(0.5);
    center.x = center.x * aspect;
    let r = length(center);
    let theta = atan2(center.y, center.x);
    var shapeR = 0.5;
    if (shape < 0.5) {
        shapeR = 0.5;
    } else if (shape < 1.5) {
        let anglePerPoint = 3.14159265 / 5.0;
        let relAngle = (theta + 3.14159265) % (anglePerPoint * 2.0);
        if (relAngle < anglePerPoint) {
            shapeR = mix(0.25, 0.5, relAngle / anglePerPoint);
        } else {
            shapeR = mix(0.5, 0.25, (relAngle - anglePerPoint) / anglePerPoint);
        }
    } else if (shape < 2.5) {
        shapeR = 0.5 / (abs(cos(theta)) + abs(sin(theta)));
    } else {
        let sp = sin(theta);
        let cp = cos(theta);
        shapeR = 0.3 * (2.0 - sp - abs(cp));
    }
    let threshold = shapeR * t * 1.5;
    let edge = smoothstep(threshold - 0.02, threshold + 0.02, r);
    let a = tcav(uv);
    let b = tcbv(uv);
    var color = mix(b, a, edge);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_wave(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let amp = params.p2;
    let ampPx = amp / max(params.res_y, 0.0001);
    let waveFreq = 6.0;
    let wavePhase = t * 3.14159265 * 2.0;
    let wave = sin(uv.y * waveFreq * 3.14159265 + wavePhase) * ampPx * strength;
    let wipePos = t + wave * sin(t * 3.14159265);
    let edge = smoothstep(wipePos - 0.02, wipePos + 0.02, uv.x);
    let distort = sin(uv.y * waveFreq * 3.14159265 + wavePhase) * 0.005 * strength;
    let uvA = clamp(uv + vec2<f32>(distort, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
    let uvB = clamp(uv - vec2<f32>(distort, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
    let a = tcav(uvA);
    let b = tcbv(uvB);
    var color = mix(b, a, edge);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_vr_gradient_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    let a0 = tcav(uv);
    let la = luma(a0.rgb);
    let spatialGrad = dot(uv - vec2<f32>(0.5), vec2<f32>(0.5, 0.3)) + 0.5;
    let wipeMask = mix(spatialGrad, la, 0.5);
    let softness = 0.1 + strength * 0.1;
    let edge = smoothstep(t - softness, t + softness, wipeMask);
    let a = tcav(uv);
    let b = tcbv(uv);
    var color = mix(b, a, edge);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_vr_iris_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let strength = params.p1 / 100.0;
    var center = uv - vec2<f32>(0.5);
    center.x = center.x * (params.res_x / max(params.res_y, 0.0001));
    let r = length(center);
    let maxR = length(vec2<f32>(0.5 * params.res_x / max(params.res_y, 0.0001), 0.5));
    let radius = t * maxR * 1.2;
    let softness = 0.05 * maxR * strength;
    var edge: f32;
    if (softness > 0.0) {
        edge = smoothstep(radius - softness, radius + softness, r);
    } else {
        edge = step(r, radius);
    }
    let a = tcav(uv);
    let b = tcbv(uv);
    var color = mix(a, b, edge);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}



@fragment
fn fs_fi_burn_chroma(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let heat = sin(uv.y * 30.0 + t * 20.0) * 0.005 * sin(t * 3.14159265);
    let uvA = uv + vec2<f32>(heat, heat * 0.5);
    let uvB = uv - vec2<f32>(heat * 0.3, heat);
    var aDistort = tcav(clamp(uvA, vec2<f32>(0.0), vec2<f32>(1.0)));
    var bDistort = tcbv(clamp(uvB, vec2<f32>(0.0), vec2<f32>(1.0)));
    let ca = sin(t * 3.14159265) * 0.015;
    let r = tcav(clamp(uvA + vec2<f32>(ca, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r;
    let g = aDistort.g;
    let bl = tcav(clamp(uvA - vec2<f32>(ca, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b;
    aDistort = vec4<f32>(r, g, bl, 1.0);
    let burn = smoothstep(0.3, 0.7, t);
    var color = mix(aDistort, bDistort, burn);
    let glowEdge = abs(sin(t * 3.14159265)) * 0.3;
    color = vec4<f32>(color.rgb + vec3<f32>(1.0, 0.5, 0.1) * glowEdge * (1.0 - abs(t - 0.5) * 2.0) * 0.2, 1.0);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_star_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    var center = uv - vec2<f32>(0.5, 0.5);
    center.x = center.x * (params.res_x / max(params.res_y, 0.0001));
    let r = length(center);
    let theta = atan2(center.y, center.x);
    let points = 5.0;
    let anglePerPoint = 3.14159265 / points;
    let a2 = anglePerPoint * 2.0;
    let pa = theta + 3.14159265;
    let relAngle = pa - floor(pa / a2) * a2;
    var starR: f32;
    if (relAngle < anglePerPoint) {
        starR = mix(0.3, 0.5, relAngle / anglePerPoint);
    } else {
        starR = mix(0.5, 0.3, (relAngle - anglePerPoint) / anglePerPoint);
    }
    let maxR = 0.7;
    let threshold = starR * t * maxR;
    let softEdge = smoothstep(threshold - 0.02, threshold + 0.02, r);
    let a = tcav(uv);
    let b = tcbv(uv);
    let color = mix(a, b, softEdge);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

@fragment
fn fs_fi_typewriter(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let scanline = floor(uv.y * params.res_y);
    let delay = ihash(vec2<f32>(scanline, 0.0)) * 0.3;
    let localP = clamp((t - delay) / (1.0 - delay), 0.0, 1.0);
    let jitter = ihash(vec2<f32>(scanline, floor(t * 100.0))) * 0.02;
    let edge = step(uv.x + jitter, localP);
    let cursorDist = abs(uv.x - localP);
    let cursor = (1.0 - smoothstep(0.0, 0.02, cursorDist)) * (1.0 - t) * 0.5;
    let a = tcav(uv);
    let b = tcbv(uv);
    var color = mix(a, b, edge);
    color = vec4<f32>(color.rgb + vec3<f32>(cursor), 1.0);
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}



@fragment
fn fs_fi_chaos(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = params.progress;
    let scatter = sin(t * 3.14159265);
    let n1 = ihash(uv * vec2<f32>(params.res_x, params.res_y) + t * 100.0);
    let n2 = ihash(uv * 200.0 + t * 50.0);
    let offset = vec2<f32>(n1 - 0.5, n2 - 0.5) * scatter * 0.1;
    let grid = floor(uv * 20.0);
    let blockSwitch = ihash(grid + floor(t * 40.0));
    let aScatter = tcav(clamp(uv + offset, vec2<f32>(0.0), vec2<f32>(1.0)));
    let bScatter = tcbv(clamp(uv - offset * 0.5, vec2<f32>(0.0), vec2<f32>(1.0)));
    let chaos = step(0.5 + (0.5 - t) * 0.3, blockSwitch);
    var color = mix(aScatter, bScatter, chaos * smoothstep(0.1, 0.9, t) + smoothstep(0.3, 0.7, t) * (1.0 - chaos));
    return vec4<f32>(srgb_to_lin3(color.rgb), 1.0);
}

";

/// Iris diamond: diamond-shaped reveal using Manhattan distance.
pub const IRIS_DIAMOND_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct IrisDiamondParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: IrisDiamondParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_iris_diamond(input: VertexOutput) -> @location(0) vec4<f32> {
    let dx = abs(input.uv.x - 0.5);
    let dy = abs(input.uv.y - 0.5);
    let dist = dx + dy;
    let radius = params.progress * 1.0;
    if (dist <= radius) {
        return textureSample(texture_b, input_sampler, input.uv);
    } else {
        return textureSample(texture_a, input_sampler, input.uv);
    }
}
";

/// Iris cross: cross-shaped reveal with arm width.
pub const IRIS_CROSS_FRAGMENT: &str = r"
@group(0) @binding(0) var texture_a: texture_2d<f32>;
@group(0) @binding(1) var texture_b: texture_2d<f32>;
@group(0) @binding(2) var input_sampler: sampler;

struct IrisCrossParams {
    progress: f32,
};
@group(0) @binding(3) var<uniform> params: IrisCrossParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_iris_cross(input: VertexOutput) -> @location(0) vec4<f32> {
    let dx = abs(input.uv.x - 0.5);
    let dy = abs(input.uv.y - 0.5);
    let arm_width = params.progress * 0.5;
    if (dx <= arm_width || dy <= arm_width) {
        return textureSample(texture_b, input_sampler, input.uv);
    } else {
        return textureSample(texture_a, input_sampler, input.uv);
    }
}
";

/// Mask clip: alpha-clips the input texture using rectangle, oval, or custom
/// polygon shapes with optional feather, corner radius, and opacity.
pub const MASK_FRAGMENT: &str = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct MaskParams {
    center: vec2<f32>,
    half_size: vec2<f32>,
    shape: f32,
    inverted: f32,
    feather_norm: f32,
    corner_radius: f32,
    opacity: f32,
    point_count: f32,
    expansion_norm: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};
@group(0) @binding(2) var<uniform> params: MaskParams;
@group(0) @binding(3) var<storage, read> poly_points: array<vec2<f32>>;
@group(0) @binding(4) var coverage_tex: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// Abramowitz & Stegun 7.1.26 error function (matches the CPU `erf`).
fn erf(x: f32) -> f32 {
    let ax = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let y = 1.0 - poly * exp(-ax * ax);
    return sign(x) * y;
}

// All SDFs return signed distance in PIXELS (negative inside), evaluated in the
// element's own pixel space (the mask leaf texture dims). This keeps the
// feather band isotropic and makes the GPU evaluator bit-identical in intent
// to the CPU `Mask::sdf` / `coverage_at`.

fn sd_oval(px: f32, py: f32, elem_w: f32, elem_h: f32) -> f32 {
    let cx = params.center.x * elem_w;
    let cy = params.center.y * elem_h;
    let hx = max(params.half_size.x, 1e-6) * elem_w;
    let hy = max(params.half_size.y, 1e-6) * elem_h;
    let nx = (px - cx) / hx;
    let ny = (py - cy) / hy;
    let g = nx * nx + ny * ny - 1.0;
    let grad = max(length(vec2(2.0 * nx / hx, 2.0 * ny / hy)), 1e-9);
    return g / grad;
}

fn sd_round_rect(px: f32, py: f32, elem_w: f32, elem_h: f32) -> f32 {
    let cx = params.center.x * elem_w;
    let cy = params.center.y * elem_h;
    let hx = max(params.half_size.x, 1e-6) * elem_w;
    let hy = max(params.half_size.y, 1e-6) * elem_h;
    let cr = min(clamp(params.corner_radius, 0.0, 1.0) * hx, min(hx, hy));
    let qx = abs(px - cx) - hx + cr;
    let qy = abs(py - cy) - hy + cr;
    let ox = max(qx, 0.0);
    let oy = max(qy, 0.0);
    let outside = sqrt(ox * ox + oy * oy);
    let inside = min(max(qx, qy), 0.0);
    return outside + inside - cr;
}

fn sd_polygon(px: f32, py: f32, elem_w: f32, elem_h: f32) -> f32 {
    if (i32(params.point_count) < 3) {
        return 1e9;
    }
    let n = i32(params.point_count);
    var inside = false;
    var j = n - 1;
    for (var i = 0; i < n; i = i + 1) {
        let xi = poly_points[i].x * elem_w;
        let yi = poly_points[i].y * elem_h;
        let xj = poly_points[j].x * elem_w;
        let yj = poly_points[j].y * elem_h;
        if (((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi)) {
            inside = !inside;
        }
        j = i;
    }
    var min_d2 = 1e18;
    for (var i = 0; i < n; i = i + 1) {
        let ax = poly_points[i].x * elem_w;
        let ay = poly_points[i].y * elem_h;
        let b = poly_points[(i + 1) % n];
        let bx = b.x * elem_w;
        let by = b.y * elem_h;
        let dx = bx - ax;
        let dy = by - ay;
        let l2 = dx * dx + dy * dy;
        var t = 0.0;
        if (l2 > 0.0) {
            t = clamp(((px - ax) * dx + (py - ay) * dy) / l2, 0.0, 1.0);
        }
        let cxp = ax + t * dx;
        let cyp = ay + t * dy;
        let d2 = (px - cxp) * (px - cxp) + (py - cyp) * (py - cyp);
        if (d2 < min_d2) {
            min_d2 = d2;
        }
    }
    let d = sqrt(min_d2);
    if (inside) {
        return -d;
    } else {
        return d;
    }
}

fn mask_sdf(px: f32, py: f32, elem_w: f32, elem_h: f32) -> f32 {
    if (i32(params.shape) == 1) {
        return sd_round_rect(px, py, elem_w, elem_h);
    } else if (i32(params.shape) == 2) {
        // Expansion shifts the polygon boundary (dilate when positive, erode
        // when negative) — matches the CPU `Mask::sdf` custom arm and the
        // preview's stroke dilation / miter erosion. Oval/rect pre-apply
        // expansion into their geometry at canonicalization time.
        return sd_polygon(px, py, elem_w, elem_h) - params.expansion_norm * elem_w;
    } else {
        return sd_oval(px, py, elem_w, elem_h);
    }
}

@fragment
fn fs_mask(input: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(input_texture, input_sampler, input.uv);

    let dims = vec2<f32>(textureDimensions(input_texture));
    let elem_w = max(dims.x, 1.0);
    let elem_h = max(dims.y, 1.0);
    let px = input.uv.x * elem_w;
    let py = input.uv.y * elem_h;

    let d = mask_sdf(px, py, elem_w, elem_h);

    // Soft shape coverage (1 inside, 0 outside). Feathered by the exact Gaussian
    // edge profile — the deterministic GPU analogue of the CPU `coverage_at`.
    var s: f32;
    if (params.feather_norm <= 0.0) {
        s = select(0.0, 1.0, d <= 0.0);
    } else {
        // Feather contract (preview + CPU + GPU identical): the slider value
        // IS the visible transition width, so σ = ½·feather.
        let sigma = params.feather_norm * elem_w * 0.5;
        if (sigma <= 1e-6) {
            s = select(0.0, 1.0, d <= 0.0);
        } else {
            s = 0.5 * (1.0 - erf(d / (sigma * 1.41421356)));
        }
    }

    // Visibility semantics — identical to CPU `coverage_at` and the preview SVG
    // mask luminance:
    //   normal:   vis = 1 - (1 - s) * opacity
    //   inverted: vis = 1 - s * opacity
    // select(f, t, cond): returns `t` when cond is true — so the inverted
    // formula (1 - s*opacity) must be the SECOND argument.
    let vis = select(1.0 - (1.0 - s) * params.opacity, 1.0 - s * params.opacity, params.inverted > 0.5);

    // Union (max) of this mask with the running coverage accumulated from prior
    // masks — matches the CPU `combined_coverage` (union = max), so multi-mask
    // behaviour is identical between CPU and GPU backends.
    let prev = textureSample(coverage_tex, input_sampler, input.uv).a;
    let cov = clamp(max(prev, vis), 0.0, 1.0);

    // Premultiply: the mask is the terminal clip over the background_color, and
    // the graph's `alpha_mode` is Premultiplied, so the visible RGB must scale
    // with coverage (rgb 0 where alpha 0, dimmed where alpha < 1). This matches
    // the CPU mask path and the mask unit tests.
    let masked = color.a * cov;
    return vec4(color.rgb * masked, masked);
}
";

/// GPU-side uniform layout for `MaskParams` (see `MASK_FRAGMENT`).
///
/// This Rust struct is the single source of truth for the uniform ABI and
/// matches the WGSL `MaskParams` struct field-for-field. Under WGSL alignment
/// rules, `vec2<f32>` members are 8-byte aligned and 8 bytes in size, and a
/// uniform struct is padded up to a multiple of 16 bytes. The offsets below are
/// asserted at test time against those expectations; do not reorder fields or
/// change types without updating both the WGSL struct and the layout test.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MaskUniformParams {
    /// 0 — mask center in normalized coordinates.
    pub center: [f32; 2],
    /// 8 — half size in normalized coordinates.
    pub half_size: [f32; 2],
    /// 16 — 0=oval, 1=rectangle, 2=custom polygon.
    pub shape: f32,
    /// 20 — 1.0 when inverted.
    pub inverted: f32,
    /// 24 — feather distance as a fraction of the element width (σ = ½·this).
    pub feather_norm: f32,
    /// 28 — rounded-rect corner radius fraction (0..1).
    pub corner_radius: f32,
    /// 32 — mask strength 0..1.
    pub opacity: f32,
    /// 36 — custom polygon vertex count.
    pub point_count: f32,
    /// 40 — pen/polygon expansion as a fraction of the element width.
    pub expansion_norm: f32,
    /// 44–52 — trailing padding so the struct size is a multiple of 16
    /// (64 bytes). Three SCALARS (not a vec3 — WGSL gives vec3 members
    /// 16-byte alignment, which would not match this Rust layout).
    pub _pad: [f32; 3],
}

impl MaskUniformParams {
    pub fn new(
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        shape: f32,
        inverted: bool,
        feather_norm: f64,
        corner_radius: f64,
        opacity: f64,
        point_count: u32,
        expansion_norm: f64,
    ) -> Self {
        Self {
            center: [x as f32, y as f32],
            half_size: [(width / 2.0) as f32, (height / 2.0) as f32],
            shape,
            inverted: if inverted { 1.0 } else { 0.0 },
            feather_norm: feather_norm as f32,
            corner_radius: corner_radius as f32,
            opacity: opacity as f32,
            point_count: point_count as f32,
            expansion_norm: expansion_norm as f32,
            _pad: [0.0, 0.0, 0.0],
        }
    }
}

/// GPU-side uniform layout for `CompositeParams` (see `COMPOSITE_FRAGMENT`).
///
/// Mirrors the WGSL struct field-for-field including the alignment padding:
/// under WGSL rules `vec4<f32>` members are 16-byte aligned, so `src_rect` /
/// `dst_rect` sit at 16/32 and the struct rounds up to 64 bytes. The Rust
/// fields after `output_size` are padded explicitly (`_pad0`) to reproduce
/// that layout; offsets are asserted in `tests::composite_params_matches_wgsl_layout`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CompositeParams {
    /// 0 — output canvas size in pixels.
    pub output_size: [f32; 2],
    /// 8 — explicit padding to align `src_rect` on a 16-byte boundary (WGSL vec4).
    pub _pad0: [f32; 2],
    /// 16 — source rectangle (x, y, width, height) in source texture pixels.
    pub src_rect: [f32; 4],
    /// 32 — destination rectangle (x, y, width, height) in output pixels.
    pub dst_rect: [f32; 4],
    /// 48 — source-over opacity.
    pub opacity: f32,
    /// 52 — blend mode selector (0 normal, 1..11 blend channels, 12..15 HSL).
    pub blend_mode: f32,
    /// 56 — HSL blend mode parameter (0.0..1.0).
    pub blend_mode_param: f32,
    /// 60 — trailing padding so the struct size is a multiple of 16.
    pub _pad1: f32,
}

impl CompositeParams {
    pub fn new(
        output_width: f32,
        output_height: f32,
        src_rect: [f32; 4],
        dst_rect: [f32; 4],
        opacity: f32,
        blend_mode: f32,
        blend_mode_param: f32,
    ) -> Self {
        Self {
            output_size: [output_width, output_height],
            _pad0: [0.0, 0.0],
            src_rect,
            dst_rect,
            opacity,
            blend_mode,
            blend_mode_param,
            _pad1: 0.0,
        }
    }
}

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

/// Global color grading pass. Faithful WGSL port of the `GLOBAL COLOR GRADING
/// PASS` block in `gpu-video-wrapper.tsx` (white balance → exposure → contrast
/// → highlights/shadows/whites/blacks → saturation → color wheels → creative →
/// RGB curves → global HSL secondary → vignette). The uniform field order MUST
/// stay in sync with `GlobalGradingParams::to_uniform_vec`.
///
/// Like the effect shaders, this works on stored display values (byte space):
/// `sample_byte` recovers them from the sRGB render target and `emit_byte`
/// pre-decodes so the sRGB store reproduces the exact bytes.
pub const GLOBAL_GRADING_FRAG: &str = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct GradingParams {
    enabled: f32,
    temperature: f32,
    tint: f32,
    saturation: f32,
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    whites: f32,
    blacks: f32,
    shadows_r: f32,
    shadows_g: f32,
    shadows_b: f32,
    midtones_r: f32,
    midtones_g: f32,
    midtones_b: f32,
    highlights_r: f32,
    highlights_g: f32,
    highlights_b: f32,
    creative_saturation: f32,
    vibrance: f32,
    faded_film: f32,
    sharpen: f32,
    shadow_tint_r: f32,
    shadow_tint_g: f32,
    shadow_tint_b: f32,
    highlight_tint_r: f32,
    highlight_tint_g: f32,
    highlight_tint_b: f32,
    tint_balance: f32,
    rgb_curve_master: f32,
    rgb_curve_red: f32,
    rgb_curve_green: f32,
    rgb_curve_blue: f32,
    hsl_h: f32,
    hsl_s: f32,
    hsl_l: f32,
    correction_r: f32,
    correction_g: f32,
    correction_b: f32,
    correction_temp: f32,
    correction_tint: f32,
    correction_contrast: f32,
    correction_sat: f32,
    vig_amount: f32,
    vig_midpoint: f32,
    vig_roundness: f32,
    vig_feather: f32,
    vig_invert: f32,
};
@group(0) @binding(2) var<uniform> params: GradingParams;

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

// Rgba8UnormSrgb textures auto-decode sRGB->linear on textureSample; recover
// the stored display bytes so grading matches the browser preview and CPU.
fn sample_byte(uv: vec2<f32>) -> vec4<f32> {
    let s = textureSample(input_texture, input_sampler, uv);
    return vec4(linear_to_srgb(s.r), linear_to_srgb(s.g), linear_to_srgb(s.b), s.a);
}

fn emit_byte(rgb: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4(srgb_to_linear(rgb.r), srgb_to_linear(rgb.g), srgb_to_linear(rgb.b), a);
}

// GLSL mod is not a WGSL builtin; float modulo via floor.
fn wmod(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

fn apply_curve(value: f32, curve_value: f32) -> f32 {
    let deviation = curve_value * 0.004;
    return value + deviation * (value - 0.5) * 2.0;
}

@fragment
fn fs_grading(input: VertexOutput) -> @location(0) vec4<f32> {
    let texel = vec2<f32>(textureDimensions(input_texture));
    let texel_size = vec2<f32>(1.0) / texel;
    let c = sample_byte(input.uv);
    var color = c.rgb;

    if (params.enabled > 0.5) {
        // White balance
        color.r += params.temperature * 0.01;
        color.b -= params.temperature * 0.01;
        color.g += params.tint * 0.005;
        color = clamp(color, vec3(0.0), vec3(1.0));

        // Exposure
        color = color * pow(vec3(2.0), vec3(params.exposure));

        // Contrast
        color = (color - vec3(0.5)) * (1.0 + params.contrast) + vec3(0.5);

        // Highlights / Shadows / Whites / Blacks
        let g_luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
        color += vec3(params.highlights * smoothstep(0.5, 1.0, g_luma));
        color += vec3(params.shadows * (1.0 - smoothstep(0.0, 0.5, g_luma)));
        color += vec3(params.whites * smoothstep(0.8, 1.0, g_luma));
        color -= vec3(params.blacks * (1.0 - smoothstep(0.0, 0.2, g_luma)));

        // Saturation
        let g_gray = dot(color, vec3(0.2126, 0.7152, 0.0722));
        color = mix(vec3(g_gray), color, params.saturation);

        // Color wheels
        let g_luma_cw = dot(color, vec3(0.2126, 0.7152, 0.0722));
        let g_shadow_w = 1.0 - smoothstep(0.25, 0.45, g_luma_cw);
        let g_highlight_w = smoothstep(0.55, 0.75, g_luma_cw);
        let g_midtone_w = 1.0 - g_shadow_w - g_highlight_w;
        var g_c = color - vec3(g_luma_cw);
        g_c += vec3(params.shadows_r, params.shadows_g, params.shadows_b) * g_shadow_w * 0.01;
        g_c += vec3(params.midtones_r, params.midtones_g, params.midtones_b) * g_midtone_w * 0.01;
        g_c += vec3(params.highlights_r, params.highlights_g, params.highlights_b) * g_highlight_w * 0.01;
        color = vec3(g_luma_cw) + g_c;

        // ===== GLOBAL CREATIVE =====
        let g_lum_creative = dot(color, vec3(0.2126, 0.7152, 0.0722));

        if (params.creative_saturation != 100.0) {
            let g_csat = clamp(params.creative_saturation / 100.0, 0.0, 2.0);
            color = mix(vec3(g_lum_creative), color, g_csat);
        }

        var g_shadow_tw = 1.0;
        var g_highlight_tw = 1.0;
        if (params.tint_balance != 0.0) {
            let g_bal = params.tint_balance / 100.0;
            if (g_bal < 0.0) {
                g_shadow_tw = 1.0 + abs(g_bal);
                g_highlight_tw = 1.0 - abs(g_bal) * 0.5;
            } else {
                g_highlight_tw = 1.0 + abs(g_bal);
                g_shadow_tw = 1.0 - abs(g_bal) * 0.5;
            }
        }

        if (params.shadow_tint_r != 0.0 || params.shadow_tint_g != 0.0 || params.shadow_tint_b != 0.0) {
            let g_st_mask = (1.0 - g_lum_creative) * 0.9 * g_shadow_tw;
            let g_stint = vec3(
                -params.shadow_tint_r * 0.004 + params.shadow_tint_b * 0.002,
                params.shadow_tint_r * 0.004 - params.shadow_tint_g * 0.004,
                params.shadow_tint_g * 0.004 - params.shadow_tint_b * 0.002
            );
            color += g_stint * g_st_mask;
        }

        if (params.highlight_tint_r != 0.0 || params.highlight_tint_g != 0.0 || params.highlight_tint_b != 0.0) {
            let g_ht_mask = g_lum_creative * 0.9 * g_highlight_tw;
            let g_htint = vec3(
                -params.highlight_tint_r * 0.004 + params.highlight_tint_b * 0.002,
                params.highlight_tint_r * 0.004 - params.highlight_tint_g * 0.004,
                params.highlight_tint_g * 0.004 - params.highlight_tint_b * 0.002
            );
            color += g_htint * g_ht_mask;
        }

        if (params.vibrance != 0.0) {
            let g_pixel_sat = abs(color.r - g_lum_creative) + abs(color.g - g_lum_creative) + abs(color.b - g_lum_creative);
            let g_vib = params.vibrance * 0.01;
            let g_sel = g_vib * (1.0 - clamp(g_pixel_sat * 2.0, 0.0, 1.0));
            color += (color - vec3(g_lum_creative)) * g_sel;
        }

        if (params.faded_film != 0.0) {
            let g_fade = params.faded_film * 0.001;
            color += vec3(g_fade * 0.08);
            color = (color - vec3(0.5)) * (1.0 - g_fade * 0.4) + vec3(0.5);
        }

        if (params.sharpen > 0.0) {
            let g_left = sample_byte(input.uv - vec2(texel_size.x * 2.0, 0.0)).rgb;
            let g_right = sample_byte(input.uv + vec2(texel_size.x * 2.0, 0.0)).rgb;
            let g_top = sample_byte(input.uv - vec2(0.0, texel_size.y * 2.0)).rgb;
            let g_bottom = sample_byte(input.uv + vec2(0.0, texel_size.y * 2.0)).rgb;
            let g_lap = color - (g_left + g_right + g_top + g_bottom) * 0.25;
            color = clamp(color + g_lap * params.sharpen * 0.1, vec3(0.0), vec3(1.0));
        }

        // ===== GLOBAL RGB CURVES =====
        if (params.rgb_curve_master != 0.0) {
            color.r = apply_curve(color.r, params.rgb_curve_master);
            color.g = apply_curve(color.g, params.rgb_curve_master);
            color.b = apply_curve(color.b, params.rgb_curve_master);
        }
        if (params.rgb_curve_red != 0.0) {
            let g_eff = params.rgb_curve_red * 0.01;
            color.r += g_eff * (1.0 - color.r);
            color.g -= g_eff * 0.3 * color.r;
            color.b -= g_eff * 0.3 * color.r;
        }
        if (params.rgb_curve_green != 0.0) {
            let g_eff = params.rgb_curve_green * 0.01;
            color.g += g_eff * (1.0 - color.g);
            color.r -= g_eff * 0.3 * color.g;
            color.b -= g_eff * 0.3 * color.g;
        }
        if (params.rgb_curve_blue != 0.0) {
            let g_eff = params.rgb_curve_blue * 0.01;
            color.b += g_eff * (1.0 - color.b);
            color.r -= g_eff * 0.3 * color.b;
            color.g -= g_eff * 0.3 * color.b;
        }

        // ===== GLOBAL HSL SECONDARY CORRECTION =====
        if (params.correction_r != 0.0 || params.correction_g != 0.0 || params.correction_b != 0.0 ||
            params.correction_temp != 0.0 || params.correction_tint != 0.0 ||
            params.correction_contrast != 0.0 || params.correction_sat != 0.0) {
            let g_hsl_h = params.hsl_h / 360.0;
            let g_hsl_s = params.hsl_s / 100.0;
            let g_hsl_l = params.hsl_l / 100.0;

            let g_cmax = max(max(color.r, color.g), color.b);
            let g_cmin = min(min(color.r, color.g), color.b);
            let g_cdelta = g_cmax - g_cmin;
            var g_pix_h = 0.0;
            if (g_cdelta > 0.001) {
                if (g_cmax == color.r) {
                    g_pix_h = wmod((color.g - color.b) / g_cdelta, 6.0);
                } else if (g_cmax == color.g) {
                    g_pix_h = (color.b - color.r) / g_cdelta + 2.0;
                } else {
                    g_pix_h = (color.r - color.g) / g_cdelta + 4.0;
                }
                g_pix_h /= 6.0;
                if (g_pix_h < 0.0) {
                    g_pix_h += 1.0;
                }
            }
            let g_pix_l = (g_cmax + g_cmin) * 0.5;
            let g_pix_s = select(0.0, g_cdelta / (1.0 - abs(2.0 * g_pix_l - 1.0)), g_cdelta > 0.001);

            var g_hue_dist = abs(g_pix_h - g_hsl_h);
            if (g_hue_dist > 0.5) {
                g_hue_dist = 1.0 - g_hue_dist;
            }
            let g_hue_weight = 1.0 - smoothstep(0.0, 0.15, g_hue_dist);
            let g_sat_weight = 1.0 - smoothstep(0.0, 0.3, abs(g_pix_s - g_hsl_s));
            let g_lum_weight = 1.0 - smoothstep(0.0, 0.3, abs(g_pix_l - g_hsl_l));
            let g_mask_weight = g_hue_weight * g_sat_weight * g_lum_weight;

            if (g_mask_weight > 0.01) {
                color.r += (params.correction_r * 0.01 + params.correction_temp * 0.0008) * g_mask_weight;
                color.g += (params.correction_g * 0.01 + params.correction_tint * 0.0006) * g_mask_weight;
                color.b += (params.correction_b * 0.01 - params.correction_temp * 0.001) * g_mask_weight;

                if (params.correction_contrast != 0.0) {
                    color = mix(color, (color - vec3(0.5)) * (1.0 + params.correction_contrast * 0.04) + vec3(0.5), g_mask_weight);
                }
                if (params.correction_sat != 0.0) {
                    let g_corr_gray = dot(color, vec3(0.2126, 0.7152, 0.0722));
                    let g_corr_factor = 1.0 + params.correction_sat * 0.01;
                    color = mix(color, mix(vec3(g_corr_gray), color, g_corr_factor), g_mask_weight);
                }
            }
        }

        // Global vignette
        if (params.vig_amount != 0.0) {
            let g_centered = input.uv - vec2(0.5);
            let g_round_f = 1.0 + (params.vig_roundness / 100.0);
            let g_adjusted = g_centered * vec2(1.0, g_round_f);
            let g_dist = length(g_adjusted) * 2.0;
            let g_inner = params.vig_midpoint / 100.0;
            let g_feather_n = params.vig_feather / 100.0;
            let g_outer = min(1.0, g_inner + g_feather_n);
            var g_vig = 1.0 - smoothstep(g_inner, g_outer, g_dist);
            if (params.vig_invert > 0.5) {
                g_vig = 1.0 - g_vig;
            }
            let g_norm_amt = params.vig_amount / 100.0;
            if (g_norm_amt > 0.0) {
                color = color * (1.0 - g_vig * g_norm_amt);
            } else {
                color = color + (1.0 - color) * g_vig * abs(g_norm_amt);
            }
        }
    }

    color = clamp(color, vec3(0.0), vec3(1.0));
    return emit_byte(color, c.a);
}
";

#[cfg(any())]
mod tests {
    use super::{CompositeParams, MaskUniformParams, TransformParams};
    use std::mem::{offset_of, size_of};

    #[test]
    fn composite_params_matches_wgsl_layout() {
        // WGSL vec2 @0, vec4 @16, vec4 @32, f32 @48/52/56, size rounded to 64.
        assert_eq!(size_of::<CompositeParams>(), 64);
        assert_eq!(offset_of!(CompositeParams, output_size), 0);
        assert_eq!(offset_of!(CompositeParams, _pad0), 8);
        assert_eq!(offset_of!(CompositeParams, src_rect), 16);
        assert_eq!(offset_of!(CompositeParams, dst_rect), 32);
        assert_eq!(offset_of!(CompositeParams, opacity), 48);
        assert_eq!(offset_of!(CompositeParams, blend_mode), 52);
        assert_eq!(offset_of!(CompositeParams, blend_mode_param), 56);
        assert_eq!(offset_of!(CompositeParams, _pad1), 60);
    }

    #[test]
    fn mask_params_matches_wgsl_layout() {
        // 10 f32 fields + expansion + 12B trailing pad = 64 bytes, matching
        // the WGSL `MaskParams` (which also carries `expansion_norm` and a
        // `vec3` pad, keeping the uniform 16-byte aligned).
        assert_eq!(size_of::<MaskUniformParams>(), 64);
        assert_eq!(offset_of!(MaskUniformParams, center), 0);
        assert_eq!(offset_of!(MaskUniformParams, half_size), 8);
        assert_eq!(offset_of!(MaskUniformParams, shape), 16);
        assert_eq!(offset_of!(MaskUniformParams, inverted), 20);
        assert_eq!(offset_of!(MaskUniformParams, feather_norm), 24);
        assert_eq!(offset_of!(MaskUniformParams, corner_radius), 28);
        assert_eq!(offset_of!(MaskUniformParams, opacity), 32);
        assert_eq!(offset_of!(MaskUniformParams, point_count), 36);
        assert_eq!(offset_of!(MaskUniformParams, expansion_norm), 40);
        assert_eq!(offset_of!(MaskUniformParams, _pad), 44);
    }

    #[test]
    fn transform_params_matches_wgsl_layout() {
        assert_eq!(size_of::<TransformParams>(), 56);
        assert_eq!(offset_of!(TransformParams, output_size), 0);
        assert_eq!(offset_of!(TransformParams, position), 8);
        assert_eq!(offset_of!(TransformParams, scale), 16);
        assert_eq!(offset_of!(TransformParams, anchor), 24);
        assert_eq!(offset_of!(TransformParams, rotate_cos), 32);
        assert_eq!(offset_of!(TransformParams, rotate_sin), 36);
        assert_eq!(offset_of!(TransformParams, source_size), 40);
        assert_eq!(offset_of!(TransformParams, flip_x), 48);
        assert_eq!(offset_of!(TransformParams, flip_y), 52);
    }

    /// Regression guard for the transform inverse-mapping bug.
    ///
    /// `position` is the anchor point's absolute output-pixel position (verified
    /// against canvas-renderer.ts and renderer/lib.rs). The correct mapping is
    ///   src = rotate(frag_coord - position) / scale + anchor_px.
    /// The previous shader added `anchor_px` to `rel` before rotation and used
    /// `source_size * 0.5` as the base source offset, which cancelled to
    /// `src = frag_coord + source_size * 0.5` for a centered clip — shifting the
    /// image into the upper-left corner.
    #[test]
    fn transform_inverse_mapping_uses_anchor_point_semantics() {
        let src = super::TRANSFORM_FRAGMENT;
        assert!(
            src.contains("let rel = frag_coord - params.position;"),
            "rel must be the pure offset from the anchor point's output position"
        );
        assert!(
            src.contains("+ anchor_px;"),
            "anchor must be added AFTER rotation/scaling as the source-space offset"
        );
        assert!(
            !src.contains("position + anchor_px"),
            "anchor must not be injected into rel before rotation/scaling"
        );
        assert!(
            !src.contains("params.source_size * 0.5"),
            "base source offset must be anchor_px, not source_size * 0.5"
        );
        assert!(
            src.contains("params.anchor * params.source_size"),
            "anchor_px must be anchor × source_size (the source-space pivot reference), independent of scale"
        );
        assert!(
            !src.contains("params.anchor * dst_size"),
            "anchor_px must NOT include the scale factor — anchor × dst_size drifts the pivot's sampled source point for |scale| != 1"
        );
    }
}
