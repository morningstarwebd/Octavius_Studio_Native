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

