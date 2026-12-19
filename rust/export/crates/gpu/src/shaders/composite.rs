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
    combine: f32,
    is_first: f32,
    // 0 = geometry SDF, 1 = matte texture, 2 = constant 0, 3 = constant 1.
    matte_mode: f32,
    // 1 = coverage, 2 = inverted (see `MatteAlpha::index`).
    matte_alpha: f32,
    matte_w: f32,
    matte_h: f32,
    // F-04: 1.0 = return premultiplied RGB (effect-mask consumer, hardware
    // over-blend); 0.0 = straight RGB (clip-mask consumer, fs_composite).
    premultiply: f32,
    _pad1: f32,
    _pad2: f32,
};
@group(0) @binding(2) var<uniform> params: MaskParams;
@group(0) @binding(3) var<storage, read> poly_points: array<vec2<f32>>;
@group(0) @binding(4) var coverage_tex: texture_2d<f32>;
@group(0) @binding(5) var matte_tex: texture_2d<f32>;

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

// CombineMode codes match `ner_mask_intel::CombineMode::index()`.
fn combine_start(mode: f32) -> f32 {
    let k = i32(mode);
    if (k == 2 || k == 3 || k == 5) {
        return 1.0;
    }
    return 0.0;
}

fn combine_cov(a0: f32, m0: f32, mode: f32) -> f32 {
    let a = clamp(a0, 0.0, 1.0);
    let m = clamp(m0, 0.0, 1.0);
    let k = i32(mode);
    if (k == 0) { return a; }
    if (k == 1) { return a + m - a * m; }
    if (k == 2) { return a * (1.0 - m); }
    if (k == 3) { return a * m; }
    if (k == 4) { return max(a, m); }
    if (k == 5) { return min(a, m); }
    return a + m - 2.0 * a * m;
}

// Bilinear matte sample with the SAME normalized mapping as CPU
// `MatteFrame::sample_norm`: texel coordinate = n * (size - 1), edge-clamped.
// textureLoad is used deliberately so no sampler/filtering state can change
// the result between backends.
fn sample_matte(uv: vec2<f32>) -> f32 {
    let w = max(params.matte_w, 1.0);
    let h = max(params.matte_h, 1.0);
    // Canonical pixel-center sampling: uv is a continuous normalized
    // coordinate; a fragment at pixel center (x+0.5)/w lands on texel x.
    let fx = clamp(clamp(uv.x, 0.0, 1.0) * w - 0.5, 0.0, w - 1.0);
    let fy = clamp(clamp(uv.y, 0.0, 1.0) * h - 0.5, 0.0, h - 1.0);
    let x0 = i32(floor(fx));
    let y0 = i32(floor(fy));
    let x1 = min(x0 + 1, i32(w) - 1);
    let y1 = min(y0 + 1, i32(h) - 1);
    let tx = fx - floor(fx);
    let ty = fy - floor(fy);
    let v00 = textureLoad(matte_tex, vec2<i32>(x0, y0), 0).r;
    let v10 = textureLoad(matte_tex, vec2<i32>(x1, y0), 0).r;
    let v01 = textureLoad(matte_tex, vec2<i32>(x0, y1), 0).r;
    let v11 = textureLoad(matte_tex, vec2<i32>(x1, y1), 0).r;
    let top = mix(v00, v10, tx);
    let bottom = mix(v01, v11, tx);
    return clamp(mix(top, bottom, ty), 0.0, 1.0);
}

@fragment
fn fs_mask(input: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(input_texture, input_sampler, input.uv);

    let dims = vec2<f32>(textureDimensions(input_texture));
    let elem_w = max(dims.x, 1.0);
    let elem_h = max(dims.y, 1.0);
    let px = input.uv.x * elem_w;
    let py = input.uv.y * elem_h;

    // Raw shape coverage (1 inside, 0 outside). Matte entries substitute the
    // resolved frame for the SDF; geometry/feather are not evaluated for them,
    // matching CPU `ResolvedMaskStack`.
    var s: f32;
    let matte_mode = i32(params.matte_mode);
    if (matte_mode != 0) {
        if (matte_mode == 1) {
            s = sample_matte(input.uv);
        } else if (matte_mode == 2) {
            s = 0.0;
        } else {
            s = 1.0;
        }
        if (params.matte_alpha > 1.5) {
            s = 1.0 - s;
        }
    } else {
        let d = mask_sdf(px, py, elem_w, elem_h);
        // Soft shape coverage. Feathered by the exact Gaussian edge profile —
        // the deterministic GPU analogue of the CPU `coverage_at`.
        if (params.feather_norm <= 0.0) {
            s = select(0.0, 1.0, d <= 0.0);
        } else {
            // Feather contract (preview + CPU + GPU identical): the slider
            // value IS the visible transition width, so σ = ½·feather.
            let sigma = params.feather_norm * elem_w * 0.5;
            if (sigma <= 1e-6) {
                s = select(0.0, 1.0, d <= 0.0);
            } else {
                s = 0.5 * (1.0 - erf(d / (sigma * 1.41421356)));
            }
        }
    }

    // Visibility semantics — identical to CPU `coverage_at` and the preview SVG
    // mask luminance:
    //   normal:   vis = 1 - (1 - s) * opacity
    //   inverted: vis = 1 - s * opacity
    // select(f, t, cond): returns `t` when cond is true — so the inverted
    // formula (1 - s*opacity) must be the SECOND argument.
    let vis = select(1.0 - (1.0 - s) * params.opacity, 1.0 - s * params.opacity, params.inverted > 0.5);

    // Fold this mask into the running coverage with its combine mode — the
    // GPU analogue of CPU `Mask::combined_coverage` (same formulas, same
    // `start()` seeding for the first mask in the stack).
    let prev = textureSample(coverage_tex, input_sampler, input.uv).a;
    let base = select(prev, combine_start(params.combine), params.is_first > 0.5);
    let cov = clamp(combine_cov(base, vis, params.combine), 0.0, 1.0);

    // F-04 alpha contract: coverage scales ALPHA in both modes. RGB
    // representation is consumer-selected via `premultiply`:
    //   clip mask (premultiply=0, straight): the following fs_composite
    //     treats its source as straight and multiplies by src_a itself —
    //     exactly like the CPU mask path (eff_opacity = opacity*cov).
    //     Returning premultiplied RGB here double-multiplied partial
    //     coverage (measured: 50% matte green GPU 138 vs CPU 188).
    //   effect mask (premultiply=1): the hardware over-blend
    //     (One, OneMinusSrcAlpha) in over_blend_composite expects
    //     premultiplied source to compute mix(input, effected, cov).
    let masked = color.a * cov;
    let rgb = select(color.rgb, color.rgb * masked, params.premultiply > 0.5);
    return vec4(rgb, masked);
}
";

/// FP16 variant of `MASK_FRAGMENT`: identical SDF/matte/combine coverage
/// evaluation, but the input is a linear premultiplied working texture and the
/// output keeps that representation (`rgb·cov`, `a·cov`). The coverage
/// accumulator texture and render target are `Rgba16Float` in this path.
pub fn fp16_mask_fragment() -> String {
    const RGBA8_TAIL: &str = "    let masked = color.a * cov;\n    let rgb = select(color.rgb, color.rgb * masked, params.premultiply > 0.5);\n    return vec4(rgb, masked);";
    const FP16_TAIL: &str = "    // FP16 working textures are linear premultiplied: scaling premultiplied\n    // colour and alpha by coverage preserves the premultiplied invariant.\n    return vec4(color.rgb * cov, color.a * cov);";
    MASK_FRAGMENT.replace(RGBA8_TAIL, FP16_TAIL)
}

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
    /// 44 — combine mode index (`ner_mask_intel::CombineMode::index`).
    pub combine: f32,
    /// 48 — 1.0 for the first mask in the stack (seeds the accumulator).
    pub is_first: f32,
    /// 52 — 0=geometry, 1=matte texture, 2=constant zero, 3=constant one.
    pub matte_mode: f32,
    /// 56 — `MatteAlpha::index()` (1=coverage, 2=inverted).
    pub matte_alpha: f32,
    /// 60 — matte width for the load-to-uv mapping.
    pub matte_w: f32,
    /// 64 — matte height for the load-to-uv mapping.
    pub matte_h: f32,
    /// 68 — F-04: 1.0 = premultiplied RGB output (effect-mask consumer);
    /// 0.0 = straight RGB (clip-mask consumer, the default in `new`).
    pub premultiply: f32,
    /// 72 — padding.
    pub _pad1: f32,
    /// 76 — padding.
    pub _pad2: f32,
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
        combine: f32,
        is_first: bool,
        matte: [f32; 4],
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
            combine,
            is_first: if is_first { 1.0 } else { 0.0 },
            matte_mode: matte[0],
            matte_alpha: matte[1],
            matte_w: matte[2],
            matte_h: matte[3],
            premultiply: 0.0,
            _pad1: 0.0,
            _pad2: 0.0,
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
