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

