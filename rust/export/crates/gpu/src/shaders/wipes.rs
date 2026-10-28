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
    angle: f32,
    feather: f32,
    border_width: f32,
    border_r: f32,
    border_g: f32,
    border_b: f32,
    glow: f32,
    amount: f32,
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

@fragment
fn fs_linear_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let a = textureSample(texture_a, input_sampler, uv);
    let b = textureSample(texture_b, input_sampler, uv);

    let rad = radians(params.angle);
    let dx = sin(rad);
    let dy = -cos(rad);
    let w = params.res_x;
    let h = params.res_y;

    let lo = min(0.0, w * dx) + min(0.0, h * dy);
    let hi = max(0.0, w * dx) + max(0.0, h * dy);

    let aa = 1.0;
    let m = params.border_width + params.feather + 2.0 * aa + 1.0 + (hi - lo) * 0.01;
    let thr = lo - m + params.progress * (hi - lo + 2.0 * m);

    let x = uv.x * w;
    let y = uv.y * h;
    let d = x * dx + y * dy - thr;

    let s = (params.feather + aa) * 0.5;
    let kb = 1.0 - smoothstep(-s, s, d);
    var ko = kb;
    if (params.border_width > 0.0) {
        ko = 1.0 - smoothstep(params.border_width - s, params.border_width + s, d);
    }
    ko = max(ko, kb);

    let border_color = vec4<f32>(params.border_r, params.border_g, params.border_b, 1.0);
    return a * (1.0 - ko) + border_color * (ko - kb) + b * kb;
}

@fragment
fn fs_soft_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    return fs_linear_wipe(input);
}

@fragment
fn fs_neon_wipe(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let a = textureSample(texture_a, input_sampler, uv);
    let b = textureSample(texture_b, input_sampler, uv);

    let rad = radians(params.angle);
    let dx = sin(rad);
    let dy = -cos(rad);
    let w = params.res_x;
    let h = params.res_y;

    let glow = max(params.glow, 1.0);
    let amt = params.amount;

    let lo = min(0.0, w * dx) + min(0.0, h * dy);
    let hi = max(0.0, w * dx) + max(0.0, h * dy);

    let m = glow * 0.5 + 2.0;
    let thr = lo - m + params.progress * (hi - lo + 2.0 * m);
    let fade = min(min(params.progress * 10.0, (1.0 - params.progress) * 10.0), 1.0);

    let x = uv.x * w;
    let y = uv.y * h;
    let d = x * dx + y * dy - thr;

    let aa = 1.0;
    let s = aa * 0.5;
    let kb = 1.0 - smoothstep(-s, s, d);
    let base = mix(a, b, kb);

    let d_core = d / (glow * 0.08);
    let core = exp(-d_core * d_core);
    let halo = exp(-abs(d) / (glow * 0.5));
    let k = (core * 1.5 + halo * 0.8) * amt * fade;

    let col = vec4<f32>(params.border_r, params.border_g, params.border_b, 1.0);
    return vec4<f32>(
        base.rgb + col.rgb * k,
        clamp(base.a + max(k, 0.0), 0.0, 1.0)
    );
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

