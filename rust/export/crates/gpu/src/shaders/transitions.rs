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

