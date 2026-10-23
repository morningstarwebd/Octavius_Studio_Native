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

