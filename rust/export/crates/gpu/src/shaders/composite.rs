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

