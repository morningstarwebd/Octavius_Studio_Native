//! WGSL bodies for the GPU coverage family shaders.

pub(super) const COLOR_BODY: &str = r"
    let s = sample_byte(input.uv); var c_rgb = s.rgb; var c_a = s.a;
    if (params.p2 > 0.5) {
        let g = dot(c_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        c_rgb = vec3<f32>(g);
    }
    if (params.p6 > 0.01) {
        c_rgb = pow(max(c_rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / params.p6));
    }
    if (params.p7 != 1.0) { c_rgb = clamp(c_rgb * params.p7, vec3<f32>(0.0), vec3<f32>(1.0)); }
    if (params.p8 != 1.0) {
        let g = dot(c_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        c_rgb = clamp(mix(vec3<f32>(g), c_rgb, params.p8), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (params.p9 != 0.0) {
        let a = params.p9 * 3.14159265 / 180.0;
        c_rgb = vec3<f32>(c_rgb.r * cos(a) - c_rgb.g * sin(a), c_rgb.r * sin(a) + c_rgb.g * cos(a), c_rgb.b);
    }
    if (params.p10 >= 2.0) { c_rgb = floor(c_rgb * params.p10 + 0.5) / params.p10; }
    if (params.p11 > 0.001) {
        let d = length(c_rgb - vec3<f32>(params.p14, params.p15, params.p16));
        if (d < params.p11 / 255.0) { c_rgb = vec3<f32>(params.p14, params.p15, params.p16); }
    }
    if (params.p12 > 0.001) {
        let dx = (input.uv.x - 0.5) * 2.0;
        let dy = (input.uv.y - 0.5) * 2.0;
        let d = clamp(length(vec2<f32>(dx, dy)) - params.p17, 0.0, 1.0);
        c_rgb = c_rgb * (1.0 - params.p12 * d);
    }
    if (params.p18 > 0.0) {
        let h = fract(sin(dot(input.uv * (1.0 + params.p18), vec2<f32>(12.9898, 78.233))) * 43758.5453);
        c_rgb = clamp(c_rgb + vec3<f32>((h - 0.5) * params.p11 / 255.0), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    return emit_byte(clamp(c_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c_a * params.p0);
";

pub(super) const KEY_BODY: &str = r"
    let s = sample_byte(input.uv); var c_rgb = s.rgb; var c_a = s.a;
    let target_col = vec3<f32>(params.p14, params.p15, params.p16);
    let luma = dot(c_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let chroma = length(c_rgb - vec3<f32>(luma));
    let tol = max(params.p11 / 255.0, 0.001);
    var key = 0.0;
    if (params.p14 + params.p15 + params.p16 > 0.0001) {
        key = clamp(1.0 - length(c_rgb - target_col) / tol, 0.0, 1.0);
    } else if (params.p11 > 0.001) {
        key = clamp(1.0 - abs(luma - 0.5) / max(params.p11 / 255.0, 0.001), 0.0, 1.0);
    }
    if (params.p2 > 0.5) { key = 1.0 - key; }
    c_a = c_a * clamp(1.0 - key, 0.0, 1.0) * params.p0;
    return emit_byte(c_rgb, c_a);
";

pub(super) const GEOMETRY_BODY: &str = r"
    let tex = vec2<f32>(textureDimensions(input_texture));
    var uv = input.uv;
    if (params.p2 > 0.5) { uv = vec2<f32>(1.0 - uv.x, uv.y); }
    if (params.p19 > 0.5) { uv = vec2<f32>(uv.x, 1.0 - uv.y); }
    var c_rgb = vec3<f32>(0.0); var c_a = 0.0;
    let in_crop = uv.x >= params.p10 / 100.0 && uv.x <= 1.0 - params.p11 / 100.0
               && uv.y >= params.p12 / 100.0 && uv.y <= 1.0 - params.p13 / 100.0;
    if (in_crop) {
        var q = (uv - vec2<f32>(0.5, 0.5)) / max(params.p1, 0.001) + vec2<f32>(0.5, 0.5);
        let a = params.p5 * 3.14159265 / 180.0;
        let cs = cos(a); let sn = sin(a);
        let d = q - vec2<f32>(0.5, 0.5);
        q = vec2<f32>(d.x * cs - d.y * sn, d.x * sn + d.y * cs) + vec2<f32>(0.5, 0.5);
        q = q + vec2<f32>(params.p3, params.p4);
        if (q.x >= 0.0 && q.x <= 1.0 && q.y >= 0.0 && q.y <= 1.0) { let s = sample_byte(q); c_rgb = s.rgb; c_a = s.a; }
    }
    return emit_byte(c_rgb, c_a * params.p0);
";

pub(super) const BLUR_BODY: &str = r"
    let tex = vec2<f32>(textureDimensions(input_texture));
    let r = clamp(params.p6, 0.0, 16.0);
    let off = vec2<f32>(r / tex.x, r / tex.y);
    var sum = vec3<f32>(0.0);
    var asum = 0.0;
    var wsum = 0.0;
    for (var dy = -2.0; dy <= 2.0; dy += 1.0) {
        for (var dx = -2.0; dx <= 2.0; dx += 1.0) {
            let s = sample_byte(input.uv + vec2<f32>(dx * off.x, dy * off.y));
            sum = sum + s.rgb;
            asum = asum + s.a;
            wsum = wsum + 1.0;
        }
    }
    let s = sample_byte(input.uv); var c_rgb = s.rgb; var c_a = s.a;
    c_rgb = mix(c_rgb, sum / wsum, min(r / 16.0, 1.0));
    c_a = min(c_a, asum / wsum) * params.p0;
    return emit_byte(clamp(c_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c_a);
";

pub(super) const SPATIAL_BODY: &str = r"
    let tex = vec2<f32>(textureDimensions(input_texture));
    var uv = input.uv;
    let s = sample_byte(uv); var c_rgb = s.rgb; var c_a = s.a;
    if (params.p18 > 0.0 && params.p10 > 0.0) {
        let cells = max(params.p10, 1.0);
        let jx = floor(uv.x * cells) / cells;
        let jy = floor(uv.y * cells) / cells;
        let s = sample_byte(vec2<f32>(jx + 0.5 / cells, jy + 0.5 / cells)); c_rgb = s.rgb; c_a = s.a;
    }
    if (params.p10 >= 2.0 && params.p11 > 0.0) {
        let q = uv * vec2<f32>(params.p10, max(params.p11, 1.0));
        let g = vec2<f32>(min(fract(q.x), 1.0 - fract(q.x)), min(fract(q.y), 1.0 - fract(q.y)));
        if (min(g.x, g.y) * tex.x < 1.0) {
            c_rgb = vec3<f32>(params.p14, params.p15, params.p16); c_a = params.p11 / 100.0 * c_a;
        }
    }
    if (params.p10 > 0.0 && params.p19 < 0.5) {
        let centre = vec2<f32>(params.p12 / 100.0, params.p13 / 100.0);
        let d = length((uv - centre) * tex);
        if (d > params.p10) { c_a = c_a * (1.0 - params.p17 / 255.0); }
    }
    if (params.p11 > 0.0 && params.p12 > 0.0) {
        let k = step(params.p11 / 100.0, fract((uv.x + uv.y) * params.p12));
        c_rgb = mix(c_rgb, vec3<f32>(params.p14, params.p15, params.p16), k);
    }
    if (params.p17 > 0.001) { c_a = c_a * (1.0 - clamp(params.p17 / 255.0, 0.0, 1.0)); }
    return emit_byte(clamp(c_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c_a * params.p0);
";

pub(super) const STYLIZE_BODY: &str = r"
    let tex = vec2<f32>(textureDimensions(input_texture));
    let s = sample_byte(input.uv); var c_rgb = s.rgb; var c_a = s.a;
    let off = vec2<f32>(1.0 / tex.x, 1.0 / tex.y);
    let gx = sample_byte(input.uv + vec2<f32>(off.x, 0.0)).r - sample_byte(input.uv - vec2<f32>(off.x, 0.0)).r;
    let gy = sample_byte(input.uv + vec2<f32>(0.0, off.y)).r - sample_byte(input.uv - vec2<f32>(0.0, off.y)).r;
    let edge = clamp(length(vec2<f32>(gx, gy)) * max(params.p11, 1.0), 0.0, 1.0);
    if (params.p17 > 0.001) {
        c_rgb = clamp(c_rgb + vec3<f32>(edge * params.p17 / 255.0), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (params.p10 >= 2.0) {
        let bx = floor(input.uv.x * tex.x / params.p10) * params.p10 / tex.x;
        let by = floor(input.uv.y * tex.y / params.p10) * params.p10 / tex.y;
        let s = sample_byte(vec2<f32>(bx, by)); c_rgb = s.rgb; c_a = s.a;
    }
    if (params.p12 > 0.001) {
        let centre = vec2<f32>(params.p12 / 100.0, params.p13 / 100.0);
        let halo = clamp(1.0 - length((input.uv - centre) * tex) / max(params.p10, 1.0), 0.0, 1.0);
        c_rgb = c_rgb + vec3<f32>(halo * 0.3);
    }
    if (params.p11 > 0.5 && params.p5 > 0.0) {
        let d = (input.uv.x - 0.5) * cos(params.p5) + (input.uv.y - 0.5) * sin(params.p5);
        if (d > (params.p12 / 100.0 - 0.5)) { c_rgb = vec3<f32>(0.0); c_a = 0.0; }
    }
    return emit_byte(clamp(c_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c_a * params.p0);
";

pub(super) const MOTION_BODY: &str = r"
    let phase = params.p19;
    let tex = vec2<f32>(textureDimensions(input_texture));
    var uv = (input.uv - vec2<f32>(0.5, 0.5)) / max(params.p1, 0.001) + vec2<f32>(0.5, 0.5);
    let a = params.p5 * 3.14159265 / 180.0;
    let d = uv - vec2<f32>(0.5, 0.5);
    uv = vec2<f32>(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) + vec2<f32>(0.5, 0.5);
    // from/to are PIXEL offsets: convert to UV before sampling.
    let shift = vec2<f32>(mix(params.p3, params.p12, phase), mix(params.p4, params.p13, phase));
    uv = uv + shift / tex;
    if (params.p18 > 0.0) {
        let s = sin((uv.x + uv.y + params.p18) * 31.4159) * params.p10 / 1000.0;
        uv = uv + vec2<f32>(s, s);
    }
    var c_rgb = vec3<f32>(0.0); var c_a = 0.0;
    if (uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0) { let s = sample_byte(uv); c_rgb = s.rgb; c_a = s.a; }
    return emit_byte(c_rgb, c_a * params.p0);
";

