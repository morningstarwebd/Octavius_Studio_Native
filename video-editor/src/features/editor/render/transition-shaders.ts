/**
 * transition-shaders.ts
 * ─────────────────────────────────────────────────────────────
 * GLSL fragment shader registry for video transitions.
 * One shader per transition kind — matches Premiere Pro architecture.
 *
 * Each shader receives:
 *   sampler2D u_textureA  — outgoing clip (current)
 *   sampler2D u_textureB  — incoming clip (next)
 *   float     u_progress  — 0.0 → 1.0 (eased)
 *   vec2      u_resolution — frame dimensions (px)
 *   + per-transition uniforms (direction, angle, bands, colors, etc.)
 */

// ─────────────────────────────────────────────────────────────
// SHARED VERTEX SHADER (fullscreen quad)
// ─────────────────────────────────────────────────────────────

export const TRANSITION_VERTEX_SHADER = `#version 300 es
precision highp float;
in vec2 a_position;
in vec2 a_texCoord;
out vec2 v_uv;
void main() {
  v_uv = a_texCoord;
  gl_Position = vec4(a_position, 0.0, 1.0);
}
`;

// ─────────────────────────────────────────────────────────────
// SHARED GLSL SNIPPETS (included at top of each fragment shader)
// ─────────────────────────────────────────────────────────────

const SHARED_HEADER = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_textureA;
uniform sampler2D u_textureB;
uniform float u_progress;
uniform vec2 u_resolution;

// Rec.709 luma
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// Gamma conversion helpers
vec3 srgbToLinear(vec3 c) { return pow(c, vec3(2.2)); }
vec3 linearToSrgb(vec3 c) { return pow(c, vec3(1.0 / 2.2)); }
vec3 mixLinear(vec3 a, vec3 b, float t) { return linearToSrgb(mix(srgbToLinear(a), srgbToLinear(b), t)); }

// Pseudo-random
float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Noise
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = hash(i);
  float b = hash(i + vec2(1.0, 0.0));
  float c = hash(i + vec2(0.0, 1.0));
  float d = hash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// -- Cross-backend deterministic hashing (ihash / iinoise) --
// fract(sin())*K hashes diverge irreducibly between GL drivers and the native
// WGSL backend (ulp differences flip pseudo-random values), which breaks any
// transition whose wipe/threshold decisions consume them. ihash uses only
// integer bit math — bit-reproducible everywhere. iinoise is value noise over
// the ihash lattice with identical smoothstep weights. The native WGSL ports
// implement the exact same functions. Used ONLY by transitions that need
// deterministic cross-backend randomness.
float ihash(vec2 p) {
  int n = int(p.x) * 374761393 + int(p.y) * 668265263;
  n = (n ^ (n >> 13)) * 1274126177;
  n = n ^ (n >> 16);
  return float(n & 0x7fffffff) / 2147483647.0;
}
float iinoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = ihash(i);
  float b = ihash(i + vec2(1.0, 0.0));
  float c = ihash(i + vec2(0.0, 1.0));
  float d = ihash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
`;

// ─────────────────────────────────────────────────────────────
// TRANSITION SHADER DEFINITION
// ─────────────────────────────────────────────────────────────

export interface TransitionShaderDef {
  /** Fragment shader GLSL source (header is prepended automatically) */
  fragment: string;
  /** Default uniform values (overridable at runtime) */
  defaultUniforms: Record<string, number>;
  /** Human-readable description */
  description: string;
}

// Helper: build a full fragment shader from body (prepends shared header)
function shader(body: string, defaultUniforms: Record<string, number> = {}, description = ""): TransitionShaderDef {
  return {
    fragment: SHARED_HEADER + "\n" + body,
    defaultUniforms,
    description,
  };
}

// ═════════════════════════════════════════════════════════════
// DISSOLVE FAMILY
// ═════════════════════════════════════════════════════════════

const CROSS_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Gamma-correct blending: sRGB → linear → blend → sRGB
  vec3 linearA = pow(a.rgb, vec3(2.2));
  vec3 linearB = pow(b.rgb, vec3(2.2));
  vec3 mixed = mix(linearA, linearB, u_progress);
  fragColor = vec4(pow(mixed, vec3(1.0 / 2.2)), 1.0);
}
`, {}, "Classic cross dissolve — gamma-correct linear blend between clips");

const ADDITIVE_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Additive dissolve (Premiere Pro-accurate): ADD pixel values together
  // Both clips at full intensity, highlights build up and clip
  // Formula: result = A * (1-progress) + B * progress + A * B (additive accumulation)
  // Simplified: result = A + B * progress (clamped to [0,1])
  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);
  // Additive: sum both clips, with B fading in via progress
  vec3 result = linearA + linearB * u_progress;
  // Clamp in linear space — highlights bloom/clip as in Premiere
  fragColor = vec4(linearToSrgb(clamp(result, 0.0, 1.0)), 1.0);
}
`, {}, "Additive dissolve — pixel values ADD together, highlights bloom and clip. A + B*progress");

const NON_ADDITIVE_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);

  // Non-additive dissolve: standard blend but with NORMALIZED weights
  // so total brightness is preserved (doesn't exceed the brighter of the two clips).
  //
  // Cross dissolve at midpoint: 0.5*A + 0.5*B — if both are bright, output is brighter
  // Non-additive: normalizes the weights so total contribution = 1.0, preventing buildup
  //
  // At progress=0.5: both clips contribute 50% but the pixel doesn't get brighter
  // This is different from cross dissolve where 0.5*A + 0.5*B can exceed max(A,B)

  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);

  float weightA = 1.0 - u_progress;
  float weightB = u_progress;

  // Normalize: if both weights are nonzero, scale so total = 1
  // This prevents the "bright flash" that cross dissolve has at midpoint
  float totalWeight = weightA + weightB;
  if (totalWeight > 0.0) {
    weightA /= totalWeight;
    weightB /= totalWeight;
  }

  // Per-pixel normalization: scale by the max luminance contribution
  // This ensures the output never exceeds the brighter of the two input pixels
  float lumA = luma(linearA);
  float lumB = luma(linearB);
  float blendedLum = luma(linearA * weightA + linearB * weightB);
  float maxLum = max(lumA, lumB);

  vec3 mixed = linearA * weightA + linearB * weightB;
  if (blendedLum > maxLum && blendedLum > 0.001) {
    mixed *= maxLum / blendedLum;
  }

  fragColor = vec4(linearToSrgb(mixed), 1.0);
}
`, {}, "Non-additive dissolve — normalized blend that preserves brightness, no additive buildup at midpoint");

const FILM_DISSOLVE = shader(`
uniform float u_exposure; // 0–100, default 30 — controls how "film-like" the dissolve is
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);

  // Film dissolve mimics optical printer dissolves:
  // 1. Non-linear curve — dissolve accelerates through the middle (optical printer lamp response)
  // 2. Lifted blacks — film stock can't hold pure black during dissolves
  // 3. Compressed highlights — film stock response compresses bright areas
  // 4. Subtle warm shift — optical printer lamp color temperature
  // 5. Desaturation during the dissolve — saturation dip at midpoint

  // Optical printer curve: peaks early (faster brightening, slower fade-out)
  // Using a cubic ease-in that front-loads the dissolve
  float p = u_progress;
  float filmCurve = 1.0 - pow(1.0 - p, 3.0); // ease-out cubic (front-loaded)

  // Film stock response: lifted blacks, compressed highlights
  float lift = 0.03 * (1.0 - abs(2.0 * p - 1.0)); // peak at midpoint
  float compress = 0.95; // film stock can't reach pure white

  // Desaturation during dissolve midpoint
  float satDrop = 1.0 - 0.15 * sin(p * 3.14159); // 15% desaturation at midpoint

  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);

  // Blend with film curve
  vec3 mixed = mix(linearA, linearB, filmCurve);

  // Apply film stock characteristics
  mixed = mixed * compress + lift; // compress highlights, lift blacks

  // Desaturate at midpoint
  float lum = luma(mixed);
  mixed = mix(vec3(lum), mixed, satDrop);

  // Subtle warm shift (optical printer lamp — slight amber tint)
  float warmth = 0.02 * sin(p * 3.14159); // peaks at midpoint
  mixed.r += warmth;
  mixed.g += warmth * 0.5;

  // Blend strength — the film characteristics are strongest at the dissolve midpoint
  float strength = u_exposure / 100.0;
  vec3 straightMix = mix(linearA, linearB, p); // standard blend for comparison
  mixed = mix(straightMix, mixed, strength * sin(p * 3.14159));

  fragColor = vec4(linearToSrgb(clamp(mixed, 0.0, 1.0)), 1.0);
}
`, { u_exposure: 30 }, "Film dissolve — optical printer simulation with lifted blacks, compressed highlights, desaturation, warm shift");

const DIP_TO_BLACK = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float halfP = u_progress * 2.0;
  if (u_progress < 0.5) {
    fragColor = vec4(a.rgb * (1.0 - halfP), 1.0);
  } else {
    fragColor = vec4(b.rgb * (halfP - 1.0), 1.0);
  }
}
`, {}, "Dip to black — both clips fade through black");

const DIP_TO_WHITE = shader(`
uniform float u_dipColor_r;
uniform float u_dipColor_g;
uniform float u_dipColor_b;
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec3 dipColor = vec3(u_dipColor_r, u_dipColor_g, u_dipColor_b);
  // Gamma-correct blending through dip color
  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);
  vec3 linearDip = srgbToLinear(dipColor);
  float halfP = u_progress * 2.0;
  vec3 mixed;
  if (u_progress < 0.5) {
    mixed = mix(linearA, linearDip, halfP);
  } else {
    mixed = mix(linearDip, linearB, halfP - 1.0);
  }
  fragColor = vec4(linearToSrgb(mixed), 1.0);
}
`, { u_dipColor_r: 1.0, u_dipColor_g: 1.0, u_dipColor_b: 1.0 }, "Dip to white — gamma-correct blend through white/color");

// ═════════════════════════════════════════════════════════════
// WIPE FAMILY
// ═════════════════════════════════════════════════════════════

const WIPE = shader(`
uniform float u_softness;  // 0–100, default 0
uniform float u_direction; // 0=left-to-right, 1=right-to-left, 2=top-to-bottom, 3=bottom-to-top
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 uv = v_uv;
  float edge;
  float s = u_softness / 100.0 * 0.15;
  if (u_direction < 0.5) {
    edge = smoothstep(u_progress - s, u_progress + s, uv.x);
  } else if (u_direction < 1.5) {
    edge = smoothstep(1.0 - u_progress - s, 1.0 - u_progress + s, uv.x);
  } else if (u_direction < 2.5) {
    edge = smoothstep(u_progress - s, u_progress + s, uv.y);
  } else {
    edge = smoothstep(1.0 - u_progress - s, 1.0 - u_progress + s, uv.y);
  }
  fragColor = mix(b, a, edge);
}
`, { u_softness: 0, u_direction: 0 }, "Clean directional wipe with optional softness");

const CHECKERBOARD = shader(`
uniform float u_width;  // 5–200 px, default 50
uniform float u_height; // 5–200 px, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Checkerboard: staggered reveal per cell
  vec2 blockSize = vec2(u_width, u_height) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);

  // Random stagger delay per cell
  float delay = hash(grid) * 0.5;
  float localP = clamp((t - delay) / (1.0 - delay), 0.0, 1.0);

  // Smooth reveal
  float edge = smoothstep(0.3, 0.7, localP);

  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_width: 50, u_height: 50 }, "Checkerboard — staggered cell reveal");

const CLOCK_WIPE = shader(`
uniform float u_startAngle; // -180 to 180, default -90 (top)
uniform float u_softness;   // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x) + 3.14159265;
  float startRad = (u_startAngle + 180.0) * 3.14159265 / 180.0;
  float relAngle = mod(angle - startRad, 6.2831853);
  float sweepAngle = u_progress * 6.2831853;
  float s = u_softness / 100.0 * 0.3;
  float edge = s > 0.0
    ? smoothstep(sweepAngle - s, sweepAngle + s, relAngle)
    : step(relAngle, sweepAngle);
  fragColor = mix(a, b, edge);
}
`, { u_startAngle: -90, u_softness: 0 }, "Clock wipe — radial sweep with optional softness");

const INSET = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float scale = 1.0 - u_progress;
  vec2 halfSize = vec2(scale * 0.5);
  vec2 center = vec2(0.5);
  vec2 dist = abs(v_uv - center);
  float s = u_softness / 100.0 * 0.08;
  float edgeX = s > 0.0 ? smoothstep(halfSize.x - s, halfSize.x + s, dist.x) : step(dist.x, halfSize.x);
  float edgeY = s > 0.0 ? smoothstep(halfSize.y - s, halfSize.y + s, dist.y) : step(dist.y, halfSize.y);
  float edge = edgeX * edgeY;
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Inset — small box expanding from center with optional softness");

const PINWHEEL = shader(`
uniform float u_blades;  // 2–12, default 4
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x) + 3.14159265;
  float bladeAngle = 6.2831853 / u_blades;
  float relAngle = mod(angle, bladeAngle);
  float bladeP = relAngle / bladeAngle;
  float s = u_softness / 100.0 * 0.15;
  float edge = s > 0.0
    ? smoothstep(u_progress - s, u_progress + s, bladeP)
    : step(bladeP, u_progress);
  fragColor = mix(a, b, edge);
}
`, { u_blades: 4, u_softness: 0 }, "Pinwheel — spinning sectors reveal with optional softness");

const RADIAL_WIPE = shader(`
uniform float u_angle;    // 0–360, default 0 (start angle)
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float theta = atan(center.y, center.x);
  float startRad = u_angle * 3.14159265 / 180.0;
  float relAngle = mod(theta - startRad, 6.2831853);
  float sweep = u_progress * 6.2831853;
  float s = u_softness / 100.0 * 0.3;
  float edge = s > 0.0
    ? smoothstep(sweep - s, sweep + s, relAngle)
    : step(relAngle, sweep);
  fragColor = mix(a, b, edge);
}
`, { u_angle: 0, u_softness: 0 }, "Radial wipe — configurable start angle with optional softness");

const RANDOM_BLOCKS = shader(`
uniform float u_blockSize; // 5–200 px, default 30
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 blockPx = vec2(u_blockSize) / u_resolution;
  vec2 grid = floor(v_uv / blockPx);
  float delay = hash(grid);
  float localP = clamp((u_progress - delay) / (1.0 - delay * 0.8), 0.0, 1.0);
  float edge = step(0.5, localP);
  fragColor = mix(a, b, edge);
}
`, { u_blockSize: 30 }, "Random blocks dissolve to reveal");

const RANDOM_WIPE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Random per-column wipe
  float n = hash(vec2(floor(v_uv.x * u_resolution.x), 0.0));
  float localP = clamp((u_progress - n * 0.5) / (1.0 - n * 0.5), 0.0, 1.0);
  float edge = step(v_uv.y, localP);
  fragColor = mix(a, b, edge);
}
`, {}, "Random wipe — random per-column dissolve");

const SPIRAL_BOXES = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spiral pattern using polar coordinates
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Spiral arm
  float spiral = fract(theta / 6.2831853 + r * 3.0 - u_progress * 2.0);
  float edge = step(spiral, 0.5);
  fragColor = mix(a, b, edge);
}
`, {}, "Spiral boxes — spiral inward reveal");

const WEDGE_WIPE = shader(`
uniform float u_softness; // 0–100, default 0 (feather wedge edge)
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Wedge: two opposing triangular sectors
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x);
  float wedge = abs(sin(angle));
  // Professional addition: feather the wedge edge
  float s = u_softness / 100.0 * 0.2;
  float edge = s > 0.0
    ? smoothstep(u_progress - s, u_progress + s, wedge)
    : step(wedge, u_progress);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Wedge wipe — wedge-shaped radial wipe with optional feather");

// ═════════════════════════════════════════════════════════════
// SLIDE / PUSH FAMILY
// ═════════════════════════════════════════════════════════════

const SLIDE = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec2 uv = v_uv;
  float dx = 0.0, dy = 0.0;
  if (u_direction < 0.5)       dx = u_progress;
  else if (u_direction < 1.5)  dx = -u_progress;
  else if (u_direction < 2.5)  dy = u_progress;
  else                         dy = -u_progress;
  // Clip A slides out
  vec2 uvA = uv - vec2(dx, dy);
  vec2 uvB = uv - vec2(dx, dy) + vec2(
    u_direction < 0.5 ? -1.0 : u_direction < 1.5 ? 1.0 : 0.0,
    u_direction < 2.5 ? (u_direction < 1.5 ? 0.0 : -1.0) : 1.0
  );
  // Simpler: just offset both clips
  vec4 a = texture(u_textureA, uv + vec2(dx, dy));
  vec4 b = texture(u_textureB, uv + vec2(dx, dy) - vec2(
    u_direction < 0.5 ? 1.0 : u_direction < 1.5 ? -1.0 : 0.0,
    u_direction >= 2.0 ? (u_direction < 2.5 ? 1.0 : -1.0) : 0.0
  ));
  // Blend based on which is in bounds
  bool aInBounds = (uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0);
  vec4 colorA = (uv.x - dx >= 0.0 && uv.x - dx <= 1.0) ? texture(u_textureA, vec2(uv.x - dx, uv.y)) : vec4(0.0);
  vec4 colorB;
  if (u_direction < 0.5) {
    colorB = (uv.x - dx + 1.0 >= 0.0 && uv.x - dx + 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x - dx + 1.0, uv.y)) : vec4(0.0);
  } else if (u_direction < 1.5) {
    colorB = (uv.x - dx - 1.0 >= 0.0 && uv.x - dx - 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x - dx - 1.0, uv.y)) : vec4(0.0);
  } else if (u_direction < 2.5) {
    colorB = (uv.y - dy + 1.0 >= 0.0 && uv.y - dy + 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x, uv.y - dy + 1.0)) : vec4(0.0);
  } else {
    colorB = (uv.y - dy - 1.0 >= 0.0 && uv.y - dy - 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x, uv.y - dy - 1.0)) : vec4(0.0);
  }
  fragColor = u_direction < 0.5 || u_direction < 1.5
    ? (uv.x < dx ? colorB : colorA)
    : (uv.y < dy ? colorB : colorA);
}
`, { u_direction: 1 }, "Slide — new clip slides over old clip");

const PUSH = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec4 a, b;
  if (u_direction < 0.5) {
    // Push from left: A moves right, B enters from left
    float off = u_progress;
    a = (v_uv.x - off >= 0.0 && v_uv.x - off <= 1.0) ? texture(u_textureA, vec2(v_uv.x - off, v_uv.y)) : vec4(0.0);
    b = (v_uv.x + 1.0 - off >= 0.0 && v_uv.x + 1.0 - off <= 1.0) ? texture(u_textureB, vec2(v_uv.x + 1.0 - off, v_uv.y)) : vec4(0.0);
  } else if (u_direction < 1.5) {
    float off = u_progress;
    a = (v_uv.x + off >= 0.0 && v_uv.x + off <= 1.0) ? texture(u_textureA, vec2(v_uv.x + off, v_uv.y)) : vec4(0.0);
    b = (v_uv.x - 1.0 + off >= 0.0 && v_uv.x - 1.0 + off <= 1.0) ? texture(u_textureB, vec2(v_uv.x - 1.0 + off, v_uv.y)) : vec4(0.0);
  } else if (u_direction < 2.5) {
    float off = u_progress;
    a = (v_uv.y - off >= 0.0 && v_uv.y - off <= 1.0) ? texture(u_textureA, vec2(v_uv.x, v_uv.y - off)) : vec4(0.0);
    b = (v_uv.y + 1.0 - off >= 0.0 && v_uv.y + 1.0 - off <= 1.0) ? texture(u_textureB, vec2(v_uv.x, v_uv.y + 1.0 - off)) : vec4(0.0);
  } else {
    float off = u_progress;
    a = (v_uv.y + off >= 0.0 && v_uv.y + off <= 1.0) ? texture(u_textureA, vec2(v_uv.x, v_uv.y + off)) : vec4(0.0);
    b = (v_uv.y - 1.0 + off >= 0.0 && v_uv.y - 1.0 + off <= 1.0) ? texture(u_textureB, vec2(v_uv.x, v_uv.y - 1.0 + off)) : vec4(0.0);
  }
  fragColor = a + b;
  fragColor.a = 1.0;
}
`, { u_direction: 1 }, "Push — new clip pushes old clip off edge");

const CENTER_SPLIT = shader(`
uniform float u_splitDir; // 0=horizontal, 1=vertical
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float split = u_progress * 0.5;
  float s = u_softness / 100.0 * 0.05;
  float edge;
  if (u_splitDir < 0.5) {
    float leftEdge = 0.5 - split;
    float rightEdge = 0.5 + split;
    if (s > 0.0) {
      float left = smoothstep(leftEdge - s, leftEdge + s, v_uv.x);
      float right = 1.0 - smoothstep(rightEdge - s, rightEdge + s, v_uv.x);
      edge = 1.0 - left * right;
    } else {
      edge = step(leftEdge, v_uv.x) * step(v_uv.x, rightEdge);
    }
  } else {
    float topEdge = 0.5 - split;
    float bottomEdge = 0.5 + split;
    if (s > 0.0) {
      float top = smoothstep(topEdge - s, topEdge + s, v_uv.y);
      float bottom = 1.0 - smoothstep(bottomEdge - s, bottomEdge + s, v_uv.y);
      edge = 1.0 - top * bottom;
    } else {
      edge = step(topEdge, v_uv.y) * step(v_uv.y, bottomEdge);
    }
  }
  fragColor = mix(a, b, edge);
}
`, { u_splitDir: 0, u_softness: 0 }, "Center split — clip splits from center with optional softness");

const WHIP = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
uniform float u_blur;      // 0–100, default 30
void main() {
  // High-speed slide with directional motion blur
  float blurPx = u_blur / 100.0 * 20.0;
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (float i = -4.0; i <= 4.0; i += 1.0) {
    float weight = 1.0 - abs(i) / 5.0;
    float t = u_progress + i * blurPx / u_resolution.x * 0.1;
    t = clamp(t, 0.0, 1.0);
    vec2 off = vec2(0.0);
    if (u_direction < 0.5)       off.x = t;
    else if (u_direction < 1.5)  off.x = -t;
    else if (u_direction < 2.5)  off.y = t;
    else                         off.y = -t;
    vec4 a = texture(u_textureA, v_uv + off);
    vec4 b = texture(u_textureB, v_uv + off - vec2(
      u_direction < 0.5 ? 1.0 : u_direction < 1.5 ? -1.0 : 0.0,
      u_direction >= 2.0 ? (u_direction < 2.5 ? 1.0 : -1.0) : 0.0
    ));
    float edge = step(v_uv.x + off.x, u_progress);
    color += mix(a, b, edge) * weight;
    total += weight;
  }
  fragColor = color / total;
  fragColor.a = 1.0;
}
`, { u_direction: 1, u_blur: 30 }, "Whip — high-speed slide with motion blur");

const BAND_SLIDE = shader(`
uniform float u_bands;     // 2–20, default 4
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float band;
  if (u_direction < 2.0) {
    band = floor(v_uv.y * u_bands);
    float localUV = fract(v_uv.y * u_bands);
    float dir = mod(band, 2.0) < 1.0 ? 1.0 : -1.0;
    float off = u_progress * dir;
    float shifted = v_uv.x + off;
    bool inA = shifted >= 0.0 && shifted <= 1.0;
    fragColor = inA ? texture(u_textureA, vec2(shifted, v_uv.y)) : texture(u_textureB, vec2(shifted - dir, v_uv.y));
  } else {
    band = floor(v_uv.x * u_bands);
    float localUV = fract(v_uv.x * u_bands);
    float dir = mod(band, 2.0) < 1.0 ? 1.0 : -1.0;
    float off = u_progress * dir;
    float shifted = v_uv.y + off;
    bool inA = shifted >= 0.0 && shifted <= 1.0;
    fragColor = inA ? texture(u_textureA, vec2(v_uv.x, shifted)) : texture(u_textureB, vec2(v_uv.x, shifted - dir));
  }
}
`, { u_bands: 4, u_direction: 0 }, "Band slide — multiple strips slide in opposite directions");

// ═════════════════════════════════════════════════════════════
// IRIS FAMILY
// ═════════════════════════════════════════════════════════════

const IRIS_ROUND = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float maxR = length(vec2(0.5 * u_resolution.x / u_resolution.y, 0.5));
  float r = length(center);
  float radius = u_progress * maxR;
  float s = u_softness / 100.0 * maxR * 0.15;
  float edge = s > 0.0
    ? smoothstep(radius - s, radius + s, r)
    : step(r, radius);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris round — circular reveal from center with optional softness");

const IRIS_BOX = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float size = u_progress * 0.5;
  float s = u_softness / 100.0 * 0.1;
  float edgeX = s > 0.0 ? smoothstep(size - s, size + s, center.x) : step(center.x, size);
  float edgeY = s > 0.0 ? smoothstep(size - s, size + s, center.y) : step(center.y, size);
  float edge = edgeX * edgeY;
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris box — rectangular reveal from center with optional softness");

const IRIS_DIAMOND = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float dist = center.x + center.y;
  float radius = u_progress * 1.0;
  float s = u_softness / 100.0 * 0.15;
  float edge = s > 0.0
    ? smoothstep(radius - s, radius + s, dist)
    : step(dist, radius);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris diamond — diamond-shaped reveal with optional softness");

const IRIS_CROSS = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float width = u_progress * 0.5;
  float s = u_softness / 100.0 * 0.1;
  float hBar = s > 0.0 ? smoothstep(width - s, width + s, center.y) : step(center.y, width);
  float vBar = s > 0.0 ? smoothstep(width - s, width + s, center.x) : step(center.x, width);
  float edge = max(hBar, vBar);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris cross — cross-shaped reveal with optional softness");

// ═════════════════════════════════════════════════════════════
// ZOOM FAMILY
// ═════════════════════════════════════════════════════════════

const CROSS_ZOOM = shader(`
uniform float u_zoomAmount; // 100–500, default 200 (%)
void main() {
  float zoom = u_zoomAmount / 100.0;
  float sinP = sin(u_progress * 3.14159265);

  // Step 1: Zoom — scale A in, B in from far
  float scaleA = 1.0 + u_progress * (zoom - 1.0);
  float scaleB = zoom - u_progress * (zoom - 1.0);
  vec2 center = vec2(0.5);
  vec2 uvA = (v_uv - center) / scaleA + center;
  vec2 uvB = (v_uv - center) / scaleB + center;

  // Step 2: Directional blur toward center (24 samples)
  vec2 dir = center - v_uv;
  float blurStrength = sinP * 0.03;
  vec3 colorA = vec3(0.0);
  vec3 colorB = vec3(0.0);
  float totalWeight = 0.0;
  for (int i = 0; i < 24; i++) {
    float t = float(i) / 24.0;
    float weight = 1.0 - abs(t - 0.5) * 0.5; // center-weighted
    vec2 off = dir * t * blurStrength;
    vec2 sampleA = uvA + off;
    vec2 sampleB = uvB + off;
    if (sampleA.x >= 0.0 && sampleA.x <= 1.0 && sampleA.y >= 0.0 && sampleA.y <= 1.0) {
      colorA += texture(u_textureA, sampleA).rgb * weight;
    }
    if (sampleB.x >= 0.0 && sampleB.x <= 1.0 && sampleB.y >= 0.0 && sampleB.y <= 1.0) {
      colorB += texture(u_textureB, sampleB).rgb * weight;
    }
    totalWeight += weight;
  }
  colorA /= totalWeight;
  colorB /= totalWeight;

  // Step 3: Chromatic aberration — offset R and B along blur direction
  vec2 chromShift = dir * 0.008 * sinP;
  vec2 sampleAR = uvA + chromShift;
  vec2 sampleAB = uvA - chromShift;
  vec2 sampleBR = uvB + chromShift;
  vec2 sampleBB = uvB - chromShift;
  if (sampleAR.x >= 0.0 && sampleAR.x <= 1.0 && sampleAR.y >= 0.0 && sampleAR.y <= 1.0) {
    colorA.r = texture(u_textureA, sampleAR).r;
  }
  if (sampleAB.x >= 0.0 && sampleAB.x <= 1.0 && sampleAB.y >= 0.0 && sampleAB.y <= 1.0) {
    colorA.b = texture(u_textureA, sampleAB).b;
  }
  if (sampleBR.x >= 0.0 && sampleBR.x <= 1.0 && sampleBR.y >= 0.0 && sampleBR.y <= 1.0) {
    colorB.r = texture(u_textureB, sampleBR).r;
  }
  if (sampleBB.x >= 0.0 && sampleBB.x <= 1.0 && sampleBB.y >= 0.0 && sampleBB.y <= 1.0) {
    colorB.b = texture(u_textureB, sampleBB).b;
  }

  // Step 4: Cross blend
  float dissolve = smoothstep(0.3, 0.7, u_progress);
  vec3 blended = mix(colorA, colorB, dissolve);

  // Step 5: Exposure pulse — slight brightness boost at peak
  float exposure = 1.0 + 0.15 * sinP;
  fragColor = vec4(blended * exposure, 1.0);
}
`, { u_zoomAmount: 200 }, "Cross zoom — directional blur + chromatic aberration + exposure pulse");

// ═════════════════════════════════════════════════════════════
// PAGE PEEL FAMILY
// ═════════════════════════════════════════════════════════════

const PAGE_PEEL = shader(`
uniform float u_shadow; // 0 or 1, default 1
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Simulate page peel with fold line moving diagonally
  float foldPos = 1.0 - u_progress;
  float distToFold = v_uv.x - foldPos;
  if (distToFold > 0.0) {
    // Front side of page (still showing A)
    fragColor = a;
    // Shadow near fold line
    if (u_shadow > 0.5) {
      float shadow = smoothstep(0.0, 0.15, distToFold);
      fragColor.rgb *= 0.5 + 0.5 * shadow;
    }
  } else {
    // Behind page: show B
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, { u_shadow: 1 }, "Page peel — peels clip back like a page");

const PAGE_TURN = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Page turn with visible underside
  float foldPos = 1.0 - u_progress;
  float distToFold = v_uv.x - foldPos;
  if (distToFold > 0.0) {
    // Front of page
    fragColor = a;
    // Shadow gradient near fold
    float shadow = smoothstep(0.0, 0.2, distToFold);
    fragColor.rgb *= 0.4 + 0.6 * shadow;
  } else if (distToFold > -0.08) {
    // Folded backside — slightly darker version of A
    fragColor = vec4(a.rgb * 0.6, 1.0);
  } else {
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, {}, "Page turn — full page turn showing underside");

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — ANIMATION FAMILY
// ═════════════════════════════════════════════════════════════

const FI_BLOCK_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Grid resolution scales with intensity (more blocks at higher intensity)
  float gridRes = mix(4.0, 12.0, strength);
  vec2 gridUV = v_uv * gridRes;
  vec2 cellID = floor(gridUV);
  vec2 cellUV = fract(gridUV);

  // Random stagger delay per block — each block starts at a different time
  float randDelay = hash(cellID) * 0.6;

  // Per-block local progress with stagger
  float localT = clamp((t - randDelay * 0.4) / (1.0 - randDelay * 0.4), 0.0, 1.0);

  // Smooth easing for block entrance (ease-out for snappy feel)
  float easedT = 1.0 - pow(1.0 - localT, 2.5);

  // Block scales up from 0 with slight overshoot
  float overshoot = 1.0 + 0.08 * sin(easedT * 3.14159);
  float blockScale = easedT * overshoot;
  blockScale = clamp(blockScale, 0.0, 1.0);

  // Block slides in from random direction
  float angle = hash(cellID + 7.77) * 6.2832;
  vec2 slideDir = vec2(cos(angle), sin(angle));
  float slideOffset = (1.0 - easedT) * 0.5;

  // Check if pixel is inside the scaled/translates block
  vec2 blockCenter = vec2(0.5) + slideDir * slideOffset;
  vec2 halfSize = vec2(blockScale * 0.5);
  vec2 dist = abs(cellUV - blockCenter);
  float inBlock = step(dist.x, halfSize.x) * step(dist.y, halfSize.y);

  // Blend: inside block shows B, outside shows A
  // Smooth edge for anti-aliasing
  float edgeX = smoothstep(halfSize.x, halfSize.x - 0.02, dist.x);
  float edgeY = smoothstep(halfSize.y, halfSize.y - 0.02, dist.y);
  float mask = inBlock * edgeX * edgeY;

  fragColor = mix(a, b, mask);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Block Motion — staggered block scale-up reveal");

const FI_FLIP_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // 3D card flip — flip around vertical center axis
  // Intensity controls number of flips (1.0 = single flip, higher = multi-flip)
  float numFlips = mix(1.0, 2.0, strength);
  float angle = t * 3.14159265 * numFlips;
  float cosA = cos(angle);

  // Perspective scale — narrower at edges simulates 3D depth
  float scaleX = abs(cosA);
  float perspective = 1.0 + (1.0 - scaleX) * 0.3 * strength;

  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center);
  uv.x /= max(scaleX * perspective, 0.001);
  uv += center;

  bool inFront = cosA >= 0.0;
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;

  vec4 color;
  if (inFront) {
    color = inBounds ? texture(u_textureA, uv) : vec4(0.0, 0.0, 0.0, 1.0);
  } else {
    // Back side: mirror X for correct orientation
    vec2 backUV = uv;
    backUV.x = 1.0 - backUV.x;
    color = (backUV.x >= 0.0 && backUV.x <= 1.0 && backUV.y >= 0.0 && backUV.y <= 1.0)
      ? texture(u_textureB, backUV) : vec4(0.0, 0.0, 0.0, 1.0);
  }

  // Edge shadow for 3D depth perception
  float edgeDist = abs(v_uv.x - 0.5);
  float edgeShadow = smoothstep(scaleX * 0.45, scaleX * 0.5, edgeDist);

  // Apply lighting — darken edges slightly for depth
  color.rgb *= mix(1.0, 0.65, edgeShadow * 0.5);
  color.a = 1.0;

  fragColor = color;
}
`, { u_intensity: 50 }, "FI: Flip Motion — 3D card flip with perspective and spine highlight");

const FI_FOLD_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Accordion fold — fold wave sweeps left-to-right
  // Both clips keep playing; the fold is a visual wipe with 3D depth
  float numFolds = max(3.0, mix(4.0, 10.0, strength));
  float x = v_uv.x;

  // Fold wave position — sweeps from 0 to 1 over the transition
  float foldPos = t;
  float panelID = floor(x * numFolds);
  float panelUV = fract(x * numFolds);

  // Each panel folds when the wave reaches it
  float panelFold = clamp((foldPos * numFolds - panelID), 0.0, 1.0);

  // Fold angle — panel rotates from 0 to PI
  float foldAngle = panelFold * 3.14159265;
  float cosF = cos(foldAngle);
  float sinF = sin(foldAngle);

  // 3D perspective: compress panel horizontally based on fold angle
  float foldScaleX = abs(cosF);
  float perspUV = (panelUV - 0.5) / max(foldScaleX, 0.001) + 0.5;

  // Fold crease shadow — darker at fold edges for 3D depth
  float creaseDist = min(abs(panelUV), abs(1.0 - panelUV));
  float creaseShadow = smoothstep(0.0, 0.12, creaseDist);

  // Ambient occlusion — deeper folds are darker
  float ao = 0.7 + 0.3 * abs(cosF);

  // Specular highlight on fold edge
  float specular = pow(max(0.0, abs(sinF)), 6.0) * 0.25 * panelFold;

  // Blend between clips based on fold progress
  // A is visible when unfolded, B is revealed as panels fold away
  float blend = smoothstep(0.3, 0.7, panelFold);

  // Sample both clips with perspective-distorted UVs
  vec2 sampleA = vec2(perspUV / numFolds + panelID / numFolds, v_uv.y);
  vec2 sampleB = vec2((1.0 - perspUV) / numFolds + panelID / numFolds, v_uv.y);

  bool aInBounds = sampleA.x >= 0.0 && sampleA.x <= 1.0;
  bool bInBounds = sampleB.x >= 0.0 && sampleB.x <= 1.0;

  vec4 colorA = aInBounds ? texture(u_textureA, sampleA) : a;
  vec4 colorB = bInBounds ? texture(u_textureB, sampleB) : b;

  // Blend between clips — both keep playing during the fold
  vec4 color = mix(colorA, colorB, blend);

  // Apply fold lighting
  color.rgb *= creaseShadow * ao;
  color.rgb += vec3(specular);
  color.a = 1.0;

  fragColor = color;
}
`, { u_intensity: 50 }, "FI: Fold Motion — accordion fold wipe with 3D depth");

const FI_POP_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Pop: clip B pops in from center with elastic overshoot
  // Premiere Pro style: fast pop-in with bounce, then settle

  // Elastic ease-out curve for pop feel
  float elastic = 1.0 - pow(2.0, -10.0 * t) * cos(t * 3.14159265 * 4.0);

  // Overshoot: scales past 1.0 then settles back
  // Intensity controls how much overshoot
  float overshootAmp = mix(0.05, 0.25, strength);
  float overshoot = 1.0 + overshootAmp * sin(t * 3.14159265 * 3.0) * pow(1.0 - t, 2.0);
  float scale = elastic * overshoot;

  // Minimum scale to avoid division explosion
  scale = max(scale, 0.01);

  vec2 center = vec2(0.5);
  vec2 uvB = (v_uv - center) / scale + center;
  bool inBounds = uvB.x >= -0.01 && uvB.x <= 1.01 && uvB.y >= -0.01 && uvB.y <= 1.01;

  // Clip A fades out as B pops in
  float fadeA = 1.0 - smoothstep(0.0, 0.4, t);

  if (inBounds) {
    vec4 bSample = texture(u_textureB, uvB);
    fragColor = mix(a, bSample, smoothstep(0.0, 0.3, t));
  } else {
    fragColor = a * fadeA;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Pop Motion — elastic pop-in with edge glow");

const FI_PULL_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Pull: clip A slides off to the left with motion blur and feathered edge
  // Premiere Pro style: smooth pull with slight scale-down and blur

  // Ease-out for natural deceleration (fast start, smooth stop)
  float pull = 1.0 - pow(1.0 - t, 2.5);

  // A moves left, compresses vertically slightly
  vec2 uvA = v_uv;
  uvA.x += pull * strength * 1.2;
  uvA.y = (uvA.y - 0.5) * (1.0 + pull * strength * 0.15) + 0.5;

  // Motion blur — horizontal blur that increases with pull speed
  float blurAmount = pull * strength * 4.0;
  vec4 aPulled = vec4(0.0);
  float total = 0.0;
  for (int i = -3; i <= 3; i++) {
    float w = 1.0 - abs(float(i)) / 4.0;
    vec2 off = vec2(float(i) * blurAmount / u_resolution.x, 0.0);
    vec2 s = uvA + off;
    if (s.x >= 0.0 && s.x <= 1.0 && s.y >= 0.0 && s.y <= 1.0) {
      aPulled += texture(u_textureA, s) * w;
    }
    total += w;
  }
  aPulled /= total;

  // Feathered edge — smooth fade near the right boundary of A
  // This prevents the harsh hard edge
  float edgeFade = smoothstep(0.0, 0.08, uvA.x);
  float pullFade = 1.0 - smoothstep(0.85, 1.0, t);

  bool aInBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;

  if (aInBounds) {
    vec4 aColor = aPulled * edgeFade * pullFade;
    // Blend A over B with feathered edge
    fragColor = mix(b, aColor, aColor.a);
  } else {
    // A has fully pulled away — show B
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Pull Motion — smooth pull with feathered edge and motion blur");

const FI_SPIN_MOTION = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spinning exit/enter: A spins out, B spins in
  float speed = u_intensity / 50.0;
  float angleA = -u_progress * 3.14159265 * speed;
  float angleB = (1.0 - u_progress) * 3.14159265 * speed;
  vec2 center = vec2(0.5);
  // Rotate A
  float cA = cos(angleA), sA = sin(angleA);
  vec2 uvA = v_uv - center;
  uvA = vec2(uvA.x * cA - uvA.y * sA, uvA.x * sA + uvA.y * cA) + center;
  // Rotate B
  float cB = cos(angleB), sB = sin(angleB);
  vec2 uvB = v_uv - center;
  uvB = vec2(uvB.x * cB - uvB.y * sB, uvB.x * sB + uvB.y * cB) + center;
  // Scale A out, B in
  float scaleA = 1.0 - u_progress * 0.5;
  float scaleB = 0.5 + u_progress * 0.5;
  uvA = (uvA - center) / scaleA + center;
  uvB = (uvB - center) / scaleB + center;
  float dissolve = smoothstep(0.3, 0.7, u_progress);
  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA2 = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB2 = bIn ? texture(u_textureB, uvB) : vec4(0.0);
  fragColor = mix(cA2, cB2, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Spin Motion — spinning enter/exit");

const FI_SPRING_MOTION = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spring overshoot: B enters with springy bounce
  float t = u_progress;
  float spring = 1.0 - cos(t * 3.14159265 * 2.5) * exp(-t * 4.0);
  float overshoot = u_intensity / 100.0 * 0.15;
  float scale = spring + overshoot * sin(t * 3.14159265 * 3.0) * exp(-t * 3.0);
  // B scales from small to full
  vec2 center = vec2(0.5);
  vec2 uvB = (v_uv - center) / max(scale, 0.001) + center;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  float reveal = smoothstep(0.2, 0.6, t);
  if (reveal > 0.01 && bIn) {
    fragColor = mix(a, texture(u_textureB, uvB), reveal);
  } else {
    fragColor = a;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Spring Motion — springy overshoot motion");

const FI_TYPEWRITER = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Typewriter: horizontal scanline reveal with slight glitch
  // ihash (SHARED_HEADER): deterministic cross-backend hash so scanline
  // delays/jitter match the native export exactly.
  float scanline = floor(v_uv.y * u_resolution.y);
  float delay = ihash(vec2(scanline, 0.0)) * 0.3;
  float localP = clamp((u_progress - delay) / (1.0 - delay), 0.0, 1.0);
  // Sharp reveal edge with slight jitter
  float jitter = ihash(vec2(scanline, floor(u_progress * 100.0))) * 0.02;
  float edge = step(v_uv.x + jitter, localP);
  // Cursor effect: bright line at reveal edge
  float cursorDist = abs(v_uv.x - localP);
  float cursor = smoothstep(0.02, 0.0, cursorDist) * (1.0 - u_progress) * 0.5;
  fragColor = mix(a, b, edge);
  fragColor.rgb += vec3(cursor);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Typewriter — text typewriter reveal transition");

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — DISTORTION FAMILY
// ═════════════════════════════════════════════════════════════

const FI_EARTHQUAKE = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Screen shake — high-frequency tremor with exponential decay
  // No dissolve — just shake on clip A, then hard cut to shake on clip B
  float envelope = sin(t * 3.14159) * exp(-t * 3.0);
  float shakeAmp = strength * 0.06 * envelope;

  // Multi-frequency shake for natural earthquake feel
  vec2 offset = vec2(
    sin(t * 47.0 + 1.3) * shakeAmp + sin(t * 113.0) * shakeAmp * 0.3,
    cos(t * 53.0 + 2.7) * shakeAmp + cos(t * 97.0) * shakeAmp * 0.3
  );

  // Rotation shake — slight angular displacement
  float rotShake = sin(t * 67.0 + 0.5) * shakeAmp * 0.02;
  float cs = cos(rotShake);
  float sn = sin(rotShake);
  vec2 centered = v_uv - 0.5;
  vec2 rotated = vec2(
    centered.x * cs - centered.y * sn,
    centered.x * sn + centered.y * cs
  ) + 0.5;

  // Hard cut at midpoint — no dissolve
  float cut = step(0.5, t);

  if (cut < 0.5) {
    // First half: clip A with shake
    vec2 uvA = rotated + offset;
    bool inBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    fragColor = inBounds ? texture(u_textureA, uvA) : vec4(0.0, 0.0, 0.0, 1.0);
  } else {
    // Second half: clip B with decaying shake
    vec2 uvB = rotated - offset * 0.5;
    bool inBounds = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    fragColor = inBounds ? texture(u_textureB, uvB) : vec4(0.0, 0.0, 0.0, 1.0);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Earthquake — screen shake with hard cut, no dissolve");

const FI_FLICKER = shader(`
uniform float u_intensity;     // 0–100, default 50
uniform float u_flickerSpeed;  // 1–30, default 5

// Frame-level randomness uses the shared cross-backend deterministic ihash
// (SHARED_HEADER) so frame selection matches the native WGSL port exactly.

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Flicker: rapid A/B alternation with random exposure variation
  // Premiere Pro style: film projector flicker effect

  // Frame-level switching between A and B
  float frameIdx = floor(t * u_flickerSpeed * 60.0);
  float switchP = step(0.5, ihash(vec2(frameIdx, 1.0)));
  vec4 current = mix(a, b, switchP);

  // Random exposure per "frame" — simulates uneven film gate illumination
  float flickerNoise = ihash(vec2(frameIdx, 0.0));
  float exposureBase = 0.6 + flickerNoise * 0.8;
  float exposure = mix(1.0, exposureBase, strength);

  // Occasional dark frames — very brief black flashes for film feel
  float darkChance = ihash(vec2(frameIdx, 3.0));
  float darkFrame = darkChance > 0.9 ? 0.2 : 1.0;

  // Color temperature flicker — slight warm/cool shift
  float tempFlicker = (ihash(vec2(frameIdx, 2.0)) - 0.5) * 0.1 * strength;

  fragColor = current * exposure * darkFrame;
  fragColor.r += tempFlicker;
  fragColor.b -= tempFlicker;

  // Final dissolve to B in the last 15% — smooth lock-in
  if (t > 0.85) {
    float finalBlend = smoothstep(0.85, 1.0, t);
    vec4 finalColor = b * mix(1.0, exposure, 1.0 - finalBlend);
    fragColor = mix(fragColor, finalColor, finalBlend);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_flickerSpeed: 5 }, "FI: Flicker — film projector flicker with exposure and temperature variation");

const FI_GLITCH_2 = shader(`
uniform float u_intensity;  // 0–100, default 50
uniform float u_blockSize;  // 1–200 px, default 20
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Advanced digital glitch: block displacement + RGB split + scanlines
  float strength = u_intensity / 100.0;
  float t = u_progress;
  float glitchIntensity = sin(t * 3.14159265) * strength;
  // Block displacement
  vec2 blockSize = vec2(u_blockSize) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);
  float blockRand = hash(grid + floor(t * 60.0));
  float displace = step(1.0 - glitchIntensity * 0.5, blockRand) * (blockRand - 0.5) * 0.1;
  vec2 uv = v_uv + vec2(displace, 0.0);
  // RGB channel split
  float rgbShift = glitchIntensity * 0.02;
  float r = texture(u_textureA, uv + vec2(rgbShift, 0.0)).r;
  float g = texture(u_textureA, uv).g;
  float bl = texture(u_textureA, uv - vec2(rgbShift, 0.0)).b;
  vec4 aGlitch = vec4(r, g, bl, 1.0);
  // Scanline effect
  float scanline = sin(v_uv.y * u_resolution.y * 0.5) * 0.5 + 0.5;
  aGlitch.rgb *= mix(1.0, scanline, glitchIntensity * 0.3);
  // B side with slight glitch
  vec2 uvB = v_uv - vec2(displace * 0.5, 0.0);
  vec4 bGlitch = texture(u_textureB, uvB);
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(aGlitch, bGlitch, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_blockSize: 20 }, "FI: Glitch 2.0 — advanced digital glitch corruption");

const FI_LIQUID_DISTORTION = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Liquid distortion: heavy fluid waves that warp both clips
  // Much stronger amplitudes for visible liquid motion
  float wave1 = sin(v_uv.y * 15.0 + t * 8.0) * 0.05 * strength;
  float wave2 = cos(v_uv.x * 12.0 - t * 6.0) * 0.04 * strength;
  float wave3 = sin((v_uv.x + v_uv.y) * 10.0 + t * 5.0) * 0.03 * strength;
  float wave4 = sin(v_uv.y * 30.0 - t * 12.0) * 0.02 * strength;

  vec2 offset = vec2(wave1 + wave3, wave2 + wave4);

  // Liquid flow: distortons peak at mid-transition
  float envelope = sin(t * 3.14159265);
  offset *= envelope;

  vec2 uvA = v_uv + offset;
  vec2 uvB = v_uv - offset * 0.7;

  // Hard cut at midpoint — liquid distortion on both halves
  float cut = step(0.5, t);
  if (cut < 0.5) {
    fragColor = texture(u_textureA, clamp(uvA, 0.0, 1.0));
  } else {
    fragColor = texture(u_textureB, clamp(uvB, 0.0, 1.0));
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Liquid Distortion — heavy fluid wave warp with hard cut");

const FI_VHS_DAMAGE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // VHS tape damage: tracking errors, color bleed, noise
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Tracking error: horizontal offset per scanline
  float tracking = noise(vec2(v_uv.y * 3.0, t * 10.0)) * 2.0 - 1.0;
  float trackError = tracking * strength * 0.05 * sin(t * 3.14159265);
  // Occasional heavy tracking glitches
  float glitch = step(0.95, hash(vec2(floor(v_uv.y * 20.0), floor(t * 30.0))));
  trackError += glitch * strength * 0.1 * (hash(vec2(v_uv.y, t)) - 0.5);
  vec2 uv = v_uv + vec2(trackError, 0.0);
  // Color bleed: offset R and B channels
  float bleed = strength * 0.015;
  float r = texture(u_textureA, uv + vec2(bleed, 0.0)).r;
  float g = texture(u_textureA, uv).g;
  float bl = texture(u_textureA, uv - vec2(bleed, 0.0)).b;
  vec4 aVHS = vec4(r, g, bl, 1.0);
  // VHS noise overlay
  float vhsNoise = hash(v_uv * u_resolution + t * 100.0) * 0.15 * strength;
  aVHS.rgb += vec3(vhsNoise);
  // B side with less damage
  vec4 bVHS = texture(u_textureB, clamp(uv - vec2(trackError * 0.3, 0.0), 0.0, 1.0));
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(aVHS, bVHS, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: VHS Damage — VHS tape damage and dropout effect");

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — ESSENTIALS FAMILY
// ═════════════════════════════════════════════════════════════

const FI_BLUR_TO_COLOR = shader(`
uniform float u_dipColor_r; // 0–1, default 0
uniform float u_dipColor_g; // 0–1, default 0
uniform float u_dipColor_b; // 0–1, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec3 dipColor = vec3(u_dipColor_r, u_dipColor_g, u_dipColor_b);
  float t = u_progress;

  // Blur to color: A blurs out to dip color, then B sharpens from it
  // Phase 1 (0-0.5): A progressively blurs and fades to dip color
  // Phase 2 (0.5-1): B sharpens from dip color

  float blurStrengthA = smoothstep(0.0, 0.5, t) * 12.0;
  float blurStrengthB = smoothstep(0.5, 1.0, t) * 12.0;

  // Gaussian-like disc blur for A
  vec3 blurredA = vec3(0.0);
  float totalA = 0.0;
  for (int i = -6; i <= 6; i++) {
    for (int j = -6; j <= 6; j++) {
      float w = exp(-float(i*i + j*j) / 18.0);
      vec2 off = vec2(float(i), float(j)) * blurStrengthA / u_resolution;
      blurredA += texture(u_textureA, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
      totalA += w;
    }
  }
  blurredA /= totalA;

  // Blur for B (reverses — sharpens from blurred)
  vec3 blurredB = vec3(0.0);
  float totalB = 0.0;
  for (int i = -6; i <= 6; i++) {
    for (int j = -6; j <= 6; j++) {
      float w = exp(-float(i*i + j*j) / 18.0);
      vec2 off = vec2(float(i), float(j)) * blurStrengthB / u_resolution;
      blurredB += texture(u_textureB, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
      totalB += w;
    }
  }
  blurredB /= totalB;

  // Phase 1: blurred A fades to dip color
  // Phase 2: dip color sharpens to B
  vec3 colorA = mix(blurredA, dipColor, smoothstep(0.0, 0.5, t));
  vec3 colorB = mix(dipColor, mix(blurredB, b.rgb, smoothstep(0.5, 1.0, t)), smoothstep(0.5, 0.6, t));

  fragColor = vec4(t < 0.5 ? colorA : colorB, 1.0);
}
`, { u_dipColor_r: 0.0, u_dipColor_g: 0.0, u_dipColor_b: 0.0 }, "FI: Blur to Color — gaussian blur to solid color dip");

const FI_BURN_CHROMA = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Chromatic burn: color-shifted dissolve with heat distortion
  float t = u_progress;
  // Heat distortion
  float heat = sin(v_uv.y * 30.0 + t * 20.0) * 0.005 * sin(t * 3.14159265);
  vec2 uvA = v_uv + vec2(heat, heat * 0.5);
  vec2 uvB = v_uv - vec2(heat * 0.3, heat);
  vec4 aDistort = texture(u_textureA, clamp(uvA, 0.0, 1.0));
  vec4 bDistort = texture(u_textureB, clamp(uvB, 0.0, 1.0));
  // Chromatic aberration during burn
  float ca = sin(t * 3.14159265) * 0.015;
  float r = texture(u_textureA, clamp(uvA + vec2(ca, 0.0), 0.0, 1.0)).r;
  float g = aDistort.g;
  float bl = texture(u_textureA, clamp(uvA - vec2(ca, 0.0), 0.0, 1.0)).b;
  aDistort = vec4(r, g, bl, 1.0);
  // Luminance-based dissolve
  float burn = smoothstep(0.3, 0.7, t);
  fragColor = mix(aDistort, bDistort, burn);
  // Burn glow
  float glowEdge = abs(sin(t * 3.14159265)) * 0.3;
  fragColor.rgb += vec3(1.0, 0.5, 0.1) * glowEdge * (1.0 - abs(t - 0.5) * 2.0) * 0.2;
  fragColor.a = 1.0;
}
`, {}, "FI: Burn Chroma — chromatic burn through transition");

const FI_CHAOS = shader(`
uniform float u_easing; // placeholder
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Chaos: random pixel scatter with temporal noise
  // ihash (SHARED_HEADER): deterministic cross-backend hashing so scatter
  // offsets and block switching match the native export exactly.
  float t = u_progress;
  float scatter = sin(t * 3.14159265); // peaks at middle
  // Multi-scale random displacement
  float n1 = ihash(v_uv * u_resolution + t * 100.0);
  float n2 = ihash(v_uv * 200.0 + t * 50.0);
  float n3 = ihash(v_uv * 50.0 + t * 200.0);
  vec2 offset = vec2(n1 - 0.5, n2 - 0.5) * scatter * 0.1;
  // Random block switching
  vec2 grid = floor(v_uv * 20.0);
  float blockSwitch = ihash(grid + floor(t * 40.0));
  vec4 aScatter = texture(u_textureA, clamp(v_uv + offset, 0.0, 1.0));
  vec4 bScatter = texture(u_textureB, clamp(v_uv - offset * 0.5, 0.0, 1.0));
  // Mix based on block chaos
  float chaos = step(0.5 + (0.5 - t) * 0.3, blockSwitch);
  fragColor = mix(aScatter, bScatter, chaos * smoothstep(0.1, 0.9, t) + smoothstep(0.3, 0.7, t) * (1.0 - chaos));
  fragColor.a = 1.0;
}
`, {}, "FI: Chaos — random chaotic pixel scatter");

const FI_MOSAIC_IMPACT = shader(`
uniform float u_blockSize; // 1–200 px, default 30
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Mosaic: pixelation builds up then dissolves
  float t = u_progress;
  float blockSize = u_blockSize;
  // Pixelation amount peaks at middle
  float pixelAmount = sin(t * 3.14159265) * blockSize;
  float pixels = max(1.0, u_resolution.x / max(pixelAmount, 1.0));
  // Pixelate UV
  vec2 pixelUV = floor(v_uv * pixels) / pixels + 0.5 / pixels;
  vec4 aPixel = texture(u_textureA, pixelUV);
  vec4 bPixel = texture(u_textureB, pixelUV);
  // Cross dissolve the pixelated frames
  float dissolve = smoothstep(0.3, 0.7, t);
  fragColor = mix(aPixel, bPixel, dissolve);
  fragColor.a = 1.0;
}
`, { u_blockSize: 30 }, "FI: Mosaic Impact — pixelation builds and dissolves");

const FI_STAR_WIPE = shader(`
uniform float u_points; // 3–12, default 5
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Star-shaped wipe
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Star shape: alternating inner/outer radius
  float points = u_points;
  float anglePerPoint = 3.14159265 / points;
  float relAngle = mod(theta + 3.14159265, anglePerPoint * 2.0);
  float starR = relAngle < anglePerPoint
    ? mix(0.3, 0.5, relAngle / anglePerPoint)
    : mix(0.5, 0.3, (relAngle - anglePerPoint) / anglePerPoint);
  // Scale star by progress
  float maxR = 0.7;
  float threshold = starR * u_progress * maxR;
  float edge = step(r, threshold);
  // Softness on edge
  float softEdge = smoothstep(threshold - 0.02, threshold + 0.02, r);
  fragColor = mix(a, b, softEdge);
  fragColor.a = 1.0;
}
`, { u_points: 5 }, "FI: Star Wipe — star-shaped wipe");

const FI_STRETCH = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Stretch: clip A stretches horizontally and pulls away, B is revealed underneath
  // Like a rubber band snap — stretches then releases

  // Stretch curve: fast stretch, then snap back
  float stretchCurve = sin(t * 3.14159265);
  float stretchX = 1.0 + stretchCurve * 0.8;

  // A stretches and slides to the left
  vec2 uvA = v_uv;
  uvA.x = (uvA.x - 0.5) / stretchX + 0.5;
  uvA.x -= t * 1.5; // slides off-screen to the left

  // B is revealed behind — slight reverse stretch for continuity
  vec2 uvB = v_uv;
  float bStretch = 1.0 + (1.0 - t) * 0.2;
  uvB.x = (uvB.x - 0.5) / bStretch + 0.5;

  bool aIn = uvA.x >= -0.1 && uvA.x <= 1.1;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0;

  if (aIn && t < 0.95) {
    // Show stretched A
    vec4 cA = texture(u_textureA, clamp(uvA, 0.0, 1.0));
    // Feathered edge at the stretch boundary
    float edgeFade = smoothstep(-0.1, 0.0, uvA.x) * smoothstep(1.1, 1.0, uvA.x);
    cA.rgb *= edgeFade;
    // Blend over B where A is transparent
    vec4 cB = bIn ? texture(u_textureB, uvB) : b;
    fragColor = mix(cB, cA, edgeFade);
  } else {
    fragColor = bIn ? texture(u_textureB, uvB) : b;
  }
  fragColor.a = 1.0;
}
`, {}, "FI: Stretch — rubber-band stretch with snap");

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — LIGHTS & BLURS FAMILY
// ═════════════════════════════════════════════════════════════

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — SMART TOOLS FAMILY
// ═════════════════════════════════════════════════════════════

const FI_MOTION_CAMERA = shader(`
uniform float u_cameraMove; // 0=dolly-in, 1=dolly-out, 2=pan-left, 3=pan-right, 4=tilt-up, 5=tilt-down
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Smooth ease-in-out with slight overshoot for cinematic camera feel
  float eased = t < 0.5
    ? 4.0 * t * t * t
    : 1.0 - pow(-2.0 * t + 2.0, 3.0) / 2.0;

  vec2 uvA = v_uv;
  vec2 uvB = v_uv;

  // Stronger movement for visible camera motion
  if (u_cameraMove < 0.5) {
    // Dolly in: A zooms in, B starts zoomed out
    float scaleA = 1.0 + eased * 0.8;
    float scaleB = 1.0 + (1.0 - eased) * 0.8;
    uvA = (v_uv - 0.5) / scaleA + 0.5;
    uvB = (v_uv - 0.5) / scaleB + 0.5;
  } else if (u_cameraMove < 1.5) {
    // Dolly out: A zooms out, B zooms in
    float scaleA = 1.0 + (1.0 - eased) * 0.8;
    float scaleB = 1.0 + eased * 0.8;
    uvA = (v_uv - 0.5) / scaleA + 0.5;
    uvB = (v_uv - 0.5) / scaleB + 0.5;
  } else if (u_cameraMove < 2.5) {
    // Pan left: A slides left, B enters from right
    uvA.x += eased * 0.5;
    uvB.x += (eased - 1.0) * 0.5;
  } else if (u_cameraMove < 3.5) {
    // Pan right: A slides right, B enters from left
    uvA.x -= eased * 0.5;
    uvB.x -= (eased - 1.0) * 0.5;
  } else if (u_cameraMove < 4.5) {
    // Tilt up: A moves up, B enters from bottom
    uvA.y += eased * 0.5;
    uvB.y += (eased - 1.0) * 0.5;
  } else {
    // Tilt down: A moves down, B enters from top
    uvA.y -= eased * 0.5;
    uvB.y -= (eased - 1.0) * 0.5;
  }

  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB = bIn ? texture(u_textureB, uvB) : vec4(0.0);

  // Hard cut at midpoint — camera movement on both sides
  float cut = step(0.5, t);
  fragColor = cut < 0.5 ? cA : cB;
  fragColor.a = 1.0;
}
`, { u_cameraMove: 0 }, "FI: Motion Camera — cinematic camera movement with hard cut");

const FI_MOTION_TWEEN = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  // Smooth tween: ease-in-out scale + position morph
  float eased = t * t * (3.0 - 2.0 * t);
  // A scales down and shifts left
  float scaleA = 1.0 - eased * 0.15;
  vec2 uvA = (v_uv - 0.5) / scaleA + 0.5;
  uvA.x += eased * 0.1;
  // B scales up from slightly smaller
  float scaleB = 0.85 + eased * 0.15;
  vec2 uvB = (v_uv - 0.5) / scaleB + 0.5;
  uvB.x -= (1.0 - eased) * 0.1;
  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB = bIn ? texture(u_textureB, uvB) : vec4(0.0);
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(cA, cB, dissolve);
  fragColor.a = 1.0;
}
`, {}, "FI: Motion Tween — morphs between clip positions using tween curves");

const FI_SHAPE_FLOW = shader(`
uniform float u_shape; // 0=circle, 1=star, 2=diamond, 3=heart
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  float shapeR = 0.5;
  if (u_shape < 0.5) {
    // Circle
    shapeR = 0.5;
  } else if (u_shape < 1.5) {
    // Star (5-point)
    float anglePerPoint = 3.14159265 / 5.0;
    float relAngle = mod(theta + 3.14159265, anglePerPoint * 2.0);
    shapeR = relAngle < anglePerPoint
      ? mix(0.25, 0.5, relAngle / anglePerPoint)
      : mix(0.5, 0.25, (relAngle - anglePerPoint) / anglePerPoint);
  } else if (u_shape < 2.5) {
    // Diamond
    shapeR = 0.5 / (abs(cos(theta)) + abs(sin(theta)));
  } else {
    // Heart
    float sp = sin(theta);
    float cp = cos(theta);
    float heartR = 0.3 * (2.0 - sp - abs(cp));
    shapeR = heartR;
  }
  // Scale shape by progress
  float threshold = shapeR * t * 1.5;
  float edge = smoothstep(threshold - 0.02, threshold + 0.02, r);
  fragColor = mix(b, a, edge);
  fragColor.a = 1.0;
}
`, { u_shape: 0 }, "FI: Shape Flow — custom shape matte wipe between clips");

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — TRANSFORMERS FAMILY
// ═════════════════════════════════════════════════════════════

const FI_3D_ROLL = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 3D cylinder roll: clip wraps around a horizontal cylinder
  float angle = t * 3.14159265;
  float cosA = cos(angle);
  float sinA = sin(angle);
  // Perspective projection
  float perspective = 1.0 / (1.0 + sinA * 0.3 * strength);
  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center) * perspective + center;
  // Lighting: simulate cylinder shading
  float light = 0.5 + 0.5 * cosA;
  // Which face is visible
  bool front = cosA >= 0.0;
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
  if (front) {
    fragColor = inBounds ? texture(u_textureA, uv) : vec4(0.0);
    fragColor.rgb *= mix(0.6, 1.0, light);
  } else {
    // Back face: show B, mirrored
    uv.x = 1.0 - uv.x;
    inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
    fragColor = inBounds ? texture(u_textureB, uv) : vec4(0.0);
    fragColor.rgb *= mix(0.6, 1.0, 1.0 - light);
  }
  // Edge shadow at the roll line
  float edgeDist = abs(v_uv.x - 0.5) - abs(cosA) * 0.5;
  float shadow = smoothstep(0.0, 0.05, edgeDist);
  fragColor.rgb *= mix(0.4, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: 3D Roll — 3D cylinder roll between clips");

const FI_3D_SPIN = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 3D cube spin: rotate around Y axis like a cube face
  float angle = t * 3.14159265 * 0.5;
  float cosA = cos(angle);
  float sinA = sin(angle);
  // Perspective
  float persp = 1.0 / (1.0 + sinA * 0.4 * strength);
  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center) * vec2(persp, 1.0) + center;
  // Lighting based on angle
  float light = 0.5 + 0.5 * cosA;
  // Phase 1: A rotates away (0..0.5)
  // Phase 2: B rotates in (0.5..1.0)
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
  if (t < 0.5) {
    float phaseT = t * 2.0;
    float phaseAngle = phaseT * 3.14159265 * 0.5;
    float pCos = cos(phaseAngle);
    float pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
    vec2 uvA = (v_uv - 0.5) * vec2(pPersp, 1.0) + 0.5;
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    fragColor = inA ? texture(u_textureA, uvA) : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 0.5 + 0.5 * pCos);
  } else {
    float phaseT = (t - 0.5) * 2.0;
    float phaseAngle = (1.0 - phaseT) * 3.14159265 * 0.5;
    float pCos = cos(phaseAngle);
    float pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
    vec2 uvB = (v_uv - 0.5) * vec2(pPersp, 1.0) + 0.5;
    bool inB = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    fragColor = inB ? texture(u_textureB, uvB) : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 0.5 + 0.5 * pCos);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: 3D Spin — 3D cube spin transition");

const FI_FILM_ROLL = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Classic film roll wind-on: vertical scroll with sprocket holes
  float rollOffset = t * 2.0; // scroll speed
  // Film strip pattern: alternating frames with sprocket margins
  float margin = 0.05;
  float inMargin = step(v_uv.x, margin) + step(1.0 - margin, v_uv.x);
  // Sprocket holes
  float sprocketY = fract(v_uv.y * 8.0 + rollOffset * 2.0);
  float sprocket = step(0.35, sprocketY) * step(sprocketY, 0.65);
  float isSprocket = inMargin * sprocket;
  // Frame area
  float frameArea = 1.0 - inMargin;
  // Scroll the frame content
  float scrollY = fract(v_uv.y + rollOffset);
  vec2 uvFrame = vec2(v_uv.x, scrollY);
  // Alternate frames: even = A, odd = B
  float frameIdx = floor((v_uv.y + rollOffset) * 4.0);
  bool showA = mod(frameIdx, 2.0) < 1.0;
  // Fade through at the seam
  float seamDist = min(abs(fract(v_uv.y + rollOffset) - 0.0), abs(fract(v_uv.y + rollOffset) - 1.0));
  float seam = smoothstep(0.02, 0.0, seamDist);
  vec4 frameColor;
  if (showA) {
    vec2 uvA = vec2((v_uv.x - margin) / (1.0 - 2.0 * margin), scrollY);
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
    frameColor = inA ? texture(u_textureA, uvA) : vec4(0.0);
  } else {
    vec2 uvB = vec2((v_uv.x - margin) / (1.0 - 2.0 * margin), scrollY);
    bool inB = uvB.x >= 0.0 && uvB.x <= 1.0;
    frameColor = inB ? texture(u_textureB, uvB) : vec4(0.0);
  }
  // Sprocket area is dark
  vec4 sprocketColor = vec4(0.05, 0.05, 0.05, 1.0);
  fragColor = frameArea > 0.5 ? frameColor : sprocketColor;
  // Seam darkening
  fragColor.rgb *= 1.0 - seam * 0.5;
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Film Roll — classic film roll wind-on effect");

const FI_LOUVER = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_panels;    // 2–24, default 8
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Venetian blind flip panels with 3D perspective
  float panelSize = 1.0 / u_panels;
  float panelIdx = floor(v_uv.y / panelSize);
  float panelY = fract(v_uv.y / panelSize);
  // Each panel flips with a slight delay
  float delay = panelIdx * 0.03;
  float panelT = clamp((t - delay) / (1.0 - delay * u_panels * 0.03), 0.0, 1.0);
  // 3D flip: cosine-based perspective
  float angle = panelT * 3.14159265;
  float cosA = cos(angle);
  // Lighting: front face lit, back face darker
  float light = 0.5 + 0.5 * cosA;
  // Which face
  bool front = cosA >= 0.0;
  // Scale Y within panel for perspective
  float scaleY = abs(cosA);
  float scaledY = (panelY - 0.5) / max(scaleY, 0.001) + 0.5;
  bool inPanel = scaledY >= 0.0 && scaledY <= 1.0;
  if (front) {
    fragColor = inPanel ? a : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, light);
  } else {
    fragColor = inPanel ? b : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 1.0 - light);
  }
  // Panel border shadow
  float borderDist = min(panelY, 1.0 - panelY);
  float shadow = smoothstep(0.0, 0.03, borderDist);
  fragColor.rgb *= mix(0.7, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_panels: 8 }, "FI: Louver — venetian blind flip panels");

const FI_MIRROR_IMPACT = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Mirror reflection: split frame, mirror one half, then dissolve
  float mirrorT = sin(t * 3.14159265) * strength;
  // Left half: normal, right half: mirrored
  vec2 uvA = v_uv;
  vec2 uvB = vec2(1.0 - v_uv.x, v_uv.y);
  // Progressive mirror effect
  float mirrorAmount = smoothstep(0.0, 0.5, t) * strength;
  vec2 uvMirror = mix(v_uv, vec2(1.0 - v_uv.x, v_uv.y), mirrorAmount);
  vec4 aMirror = texture(u_textureA, uvMirror);
  // Dissolve from mirrored A to B
  float dissolve = smoothstep(0.4, 0.8, t);
  fragColor = mix(aMirror, b, dissolve);
  // Add subtle reflection line at center
  float centerLine = smoothstep(0.01, 0.0, abs(v_uv.x - 0.5)) * (1.0 - t) * 0.5;
  fragColor.rgb += vec3(centerLine);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Mirror — mirror reflection transition");

const FI_PAGE_PEEL_IMPACT = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;

  // Apple Books-style page peel: diagonal curl with bounce and shadow
  // The page curls from bottom-right corner diagonally

  // Diagonal fold position — moves from bottom-right to top-left
  float foldX = 1.0 - t;
  float foldY = 1.0 - t;
  float diagonalDist = (v_uv.x - foldX) + (v_uv.y - foldY);
  float normalizedDist = diagonalDist / 2.0;

  // Page curl radius — wider with higher intensity
  float curlWidth = 0.08 * strength;

  // Bounce at the end — page springs slightly when it lands
  float bounce = 0.0;
  if (t > 0.85) {
    bounce = sin((t - 0.85) * 6.283 / 0.15) * 0.02 * (1.0 - t) / 0.15;
  }
  normalizedDist += bounce;

  if (normalizedDist > curlWidth) {
    // Front of page (A) — with shadow near the fold
    fragColor = a;
    float shadow = smoothstep(curlWidth, curlWidth + 0.15, normalizedDist);
    fragColor.rgb *= 0.4 + 0.6 * shadow;
  } else if (normalizedDist > 0.0) {
    // Fold curl — perspective squeeze, darker to lighter
    float curlT = normalizedDist / curlWidth;
    // The back of the curl shows through (slightly darker A)
    fragColor = vec4(a.rgb * (0.3 + 0.3 * curlT), 1.0);
    // Add subtle highlight on the curl edge catching light
    float highlight = smoothstep(0.0, 0.3, curlT) * smoothstep(1.0, 0.7, curlT);
    fragColor.rgb += vec3(highlight * 0.15);
  } else {
    // Behind page (B) — revealed area with soft shadow from page edge
    fragColor = b;
    float backShadow = smoothstep(-0.2, -curlWidth, normalizedDist);
    fragColor.rgb *= 0.7 + 0.3 * backShadow;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Page Peel Impact — diagonal Apple Books-style page curl with bounce");

const FI_PANEL_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_panels;    // 2–12, default 4
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Multi-panel wipe: frame split into panels that wipe sequentially
  float panelSize = 1.0 / u_panels;
  float panelIdx = floor(v_uv.x / panelSize);
  float panelX = fract(v_uv.x / panelSize);
  // Sequential delay per panel
  float delay = panelIdx / u_panels;
  float panelT = clamp((t - delay * 0.5) / (1.0 - delay * 0.5), 0.0, 1.0);
  // Each panel wipes left to right
  float edge = smoothstep(panelT - 0.05, panelT + 0.05, panelX);
  // Panel border shadow
  float borderDist = min(panelX, 1.0 - panelX);
  float shadow = smoothstep(0.0, 0.02, borderDist);
  fragColor = mix(b, a, edge);
  fragColor.rgb *= mix(0.8, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_panels: 4 }, "FI: Panel Wipe — multi-panel wipe across the frame");

const FI_PLATEAU_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Plateau wipe: flat-topped reveal shape with soft edges
  float centerDist = abs(v_uv.x - 0.5) + abs(v_uv.y - 0.5);
  // Plateau shape: flat in center, slopes at edges
  float plateauWidth = t * 1.5;
  float plateauEdge = smoothstep(plateauWidth - 0.1, plateauWidth + 0.1, centerDist);
  // Invert: reveal B in the plateau area
  float edge = 1.0 - plateauEdge;
  // Add glow at the plateau edge
  float edgeDist = abs(centerDist - plateauWidth);
  float glow = exp(-edgeDist * edgeDist * 100.0) * strength * 0.3;
  fragColor = mix(a, b, edge);
  fragColor.rgb += vec3(0.8, 0.9, 1.0) * glow;
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Plateau Wipe — plateau-shaped reveal wipe");

const FI_SLICE = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_slices;    // 2–32, default 8
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Slices: horizontal strips that slide apart
  float sliceSize = 1.0 / u_slices;
  float sliceIdx = floor(v_uv.y / sliceSize);
  float sliceY = fract(v_uv.y / sliceSize);
  // Alternate direction per slice
  float dir = mod(sliceIdx, 2.0) < 1.0 ? 1.0 : -1.0;
  // Slide offset with delay
  float delay = sliceIdx * 0.02;
  float sliceT = clamp((t - delay) / (1.0 - delay * u_slices * 0.02), 0.0, 1.0);
  float offset = sliceT * dir * strength * 0.5;
  // Check if slice has slid far enough to reveal B
  float revealThreshold = 0.3 * strength;
  bool revealed = abs(offset) > revealThreshold;
  // Slice border shadow
  float borderDist = min(sliceY, 1.0 - sliceY);
  float shadow = smoothstep(0.0, 0.03, borderDist);
  if (revealed) {
    fragColor = b;
  } else {
    vec2 uvA = v_uv + vec2(offset, 0.0);
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
    fragColor = inA ? texture(u_textureA, uvA) : b;
  }
  fragColor.rgb *= mix(0.8, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_slices: 8 }, "FI: Slice — slices clip into strips that slide apart");

const FI_SPLIT_IMPACT = shader(`
uniform float u_intensity;     // 0–100, default 50
uniform float u_orientation;   // 0=horizontal (splits horizontally, gap opens vertically), 1=vertical
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Split: frame splits into sections that separate
  // orientation=0 → horizontal split (top/bottom halves separate vertically)
  // orientation=1 → vertical split (left/right halves separate horizontally)
  float pos = u_orientation < 0.5 ? v_uv.y : v_uv.x;
  float splitCenter = 0.5;
  float dist = abs(pos - splitCenter);
  // Split gap grows with progress
  float gap = t * strength * 0.3;
  // Inside the gap: show B
  float inGap = step(dist, gap);
  // Edge glow at split boundaries
  float edgeDist = abs(dist - gap);
  float glow = exp(-edgeDist * edgeDist * 500.0) * strength * 0.3;
  // Outside gap: A with slight offset away from center
  float offsetDir = pos > splitCenter ? 1.0 : -1.0;
  float offset = gap * offsetDir * 0.5;
  vec2 uvA = u_orientation < 0.5
    ? vec2(v_uv.x, v_uv.y + offset)
    : vec2(v_uv.x + offset, v_uv.y);
  bool inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  vec4 cA = inA ? texture(u_textureA, uvA) : vec4(0.0);
  fragColor = inGap > 0.5 ? b : cA;
  fragColor.rgb += vec3(1.0, 0.95, 0.9) * glow;
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_orientation: 0 }, "FI: Split — splits frame into sections that separate");

const FI_STRETCH_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Elastic stretch wipe: A stretches and thins, B appears underneath
  float wipePos = t;
  // Stretch zone: band around wipe position
  float stretchWidth = 0.15 * strength;
  float distToWipe = v_uv.x - wipePos;
  float inStretch = smoothstep(-stretchWidth, -stretchWidth * 0.5, distToWipe)
                  * (1.0 - smoothstep(stretchWidth * 0.5, stretchWidth, distToWipe));
  // Stretch distortion: compress A horizontally near the wipe edge
  float stretchFactor = 1.0 + inStretch * strength * 2.0;
  vec2 uvA = v_uv;
  uvA.x = (v_uv.x - wipePos) / stretchFactor + wipePos;
  bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
  // Wipe edge
  float edge = smoothstep(wipePos - 0.01, wipePos + 0.01, v_uv.x);
  vec4 cA = inA ? texture(u_textureA, uvA) : vec4(0.0);
  fragColor = mix(b, cA, edge);
  // Add glow at stretch edge
  float glowEdge = exp(-distToWipe * distToWipe * 200.0) * strength * 0.2;
  fragColor.rgb += vec3(1.0) * glowEdge * (1.0 - t);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Stretch Wipe — elastic stretch wipe transition");

const FI_WAVE = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_amplitude; // 0–200, default 50 (px)
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Wave distortion wipe: sine wave front moves across frame
  float ampPx = u_amplitude / u_resolution.y;
  float waveFreq = 6.0;
  float wavePhase = t * 3.14159265 * 2.0;
  // Sine wave displacement
  float wave = sin(v_uv.y * waveFreq * 3.14159265 + wavePhase) * ampPx * strength;
  // Wipe position with wave modulation
  float wipePos = t + wave * sin(t * 3.14159265);
  float edge = smoothstep(wipePos - 0.02, wipePos + 0.02, v_uv.x);
  // Subtle wave distortion on both clips
  float distort = sin(v_uv.y * waveFreq * 3.14159265 + wavePhase) * 0.005 * strength;
  vec2 uvA = clamp(v_uv + vec2(distort, 0.0), 0.0, 1.0);
  vec2 uvB = clamp(v_uv - vec2(distort, 0.0), 0.0, 1.0);
  fragColor = mix(texture(u_textureB, uvB), texture(u_textureA, uvA), edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_amplitude: 50 }, "FI: Wave — wave distortion wipe");

// ═════════════════════════════════════════════════════════════
// IMMERSIVE VIDEO (360°) FAMILY
// ═════════════════════════════════════════════════════════════

const VR_CHROMA_LEAKS = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 360° chromatic leak: spherical channel separation
  vec2 center = v_uv - 0.5;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Chromatic shift varies by distance from center and angle
  float shift = strength * 0.03 * sin(t * 3.14159265);
  vec2 chromR = vec2(cos(theta + 0.5), sin(theta + 0.5)) * shift;
  vec2 chromB = vec2(cos(theta - 0.5), sin(theta - 0.5)) * shift;
  // Apply to both clips
  float rA = texture(u_textureA, clamp(v_uv + chromR, 0.0, 1.0)).r;
  float gA = a.g;
  float bA = texture(u_textureA, clamp(v_uv - chromB, 0.0, 1.0)).b;
  float rB = texture(u_textureB, clamp(v_uv + chromR * 0.5, 0.0, 1.0)).r;
  float gB = b.g;
  float bB = texture(u_textureB, clamp(v_uv - chromB * 0.5, 0.0, 1.0)).b;
  // Spherical vignette
  float vignette = 1.0 - r * 0.5;
  float dissolve = smoothstep(0.3, 0.7, t);
  vec3 colorA = vec3(rA, gA, bA) * vignette;
  vec3 colorB = vec3(rB, gB, bB) * vignette;
  fragColor = vec4(mix(colorA, colorB, dissolve), 1.0);
}
`, { u_intensity: 50 }, "VR: Chroma Leaks — 360° chromatic leak transition");

const VR_GRADIENT_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Gradient wipe for 360°: uses luminance gradient as wipe mask
  float la = luma(a.rgb);
  // Combine spatial gradient with luminance
  float spatialGrad = dot(v_uv - 0.5, vec2(0.5, 0.3)) + 0.5;
  float wipeMask = mix(spatialGrad, la, 0.5);
  // Threshold with soft edge
  float softness = 0.1 + strength * 0.1;
  float edge = smoothstep(t - softness, t + softness, wipeMask);
  fragColor = mix(b, a, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Gradient Wipe — gradient wipe for 360° content");

const VR_IRIS_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Iris wipe adapted for 360° equirectangular projection
  vec2 center = v_uv - 0.5;
  // Correct for equirectangular distortion
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  // Circular iris with equirectangular compensation
  float maxR = length(vec2(0.5 * u_resolution.x / u_resolution.y, 0.5));
  float radius = t * maxR * 1.2;
  float softness = 0.05 * maxR * strength;
  float edge = softness > 0.0
    ? smoothstep(radius - softness, radius + softness, r)
    : step(r, radius);
  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Iris Wipe — iris wipe for 360° projection");

const VR_RANDOM_BLOCKS = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Random block dissolve adapted for 360° equirect
  vec2 blockSize = vec2(30.0) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);
  // Random delay per block (seeded by position)
  float delay = hash(grid);
  float localP = clamp((t - delay * 0.6) / (1.0 - delay * 0.6), 0.0, 1.0);
  float edge = step(0.5, localP);
  // Equirect-aware: slightly larger blocks near poles
  float poleFactor = 1.0 + abs(v_uv.y - 0.5) * 0.3;
  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Random Blocks — random block dissolve for 360°");

const VR_SPHERICAL_BLUR = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Spherical blur: radial blur from center, adapted for 360°
  vec2 center = v_uv - 0.5;
  float r = length(center);
  float blurAmount = sin(t * 3.14159265) * strength * 8.0;
  // Radial blur: sample along radial direction
  vec3 blurredA = vec3(0.0);
  vec3 blurredB = vec3(0.0);
  float total = 0.0;
  for (int i = -4; i <= 4; i++) {
    float w = 1.0 - abs(float(i)) / 5.0;
    vec2 off = center * float(i) * blurAmount / (u_resolution * max(r, 0.01));
    blurredA += texture(u_textureA, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
    blurredB += texture(u_textureB, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
    total += w;
  }
  blurredA /= total;
  blurredB /= total;
  float dissolve = smoothstep(0.3, 0.7, t);
  fragColor = vec4(mix(blurredA, blurredB, dissolve), 1.0);
}
`, { u_intensity: 50 }, "VR: Spherical Blur — spherical blur transition for VR");

// ─────────────────────────────────────────────────────────────
// SHADER REGISTRY — maps transition kind → shader definition
// ─────────────────────────────────────────────────────────────

export const TRANSITION_SHADERS: Record<string, TransitionShaderDef> = {
  // Dissolve
  "fade": CROSS_DISSOLVE,
  "cross-dissolve": CROSS_DISSOLVE,
  "additive-dissolve": ADDITIVE_DISSOLVE,
  "non-additive-dissolve": NON_ADDITIVE_DISSOLVE,
  "film-dissolve": FILM_DISSOLVE,
  "dip-to-black": DIP_TO_BLACK,
  "dip-to-white": DIP_TO_WHITE,
  // Wipe
  "wipe": WIPE,
  "checkerboard": CHECKERBOARD,
  "clockWipe": CLOCK_WIPE,
  "inset": INSET,
  "pinwheel": PINWHEEL,
  "radial-wipe": RADIAL_WIPE,
  "random-blocks": RANDOM_BLOCKS,
  "random-wipe": RANDOM_WIPE,
  "spiral-boxes": SPIRAL_BOXES,
  "wedge-wipe": WEDGE_WIPE,
  // Slide / Push
  "slide": SLIDE,
  "push": PUSH,
  "center-split": CENTER_SPLIT,
  "whip": WHIP,
  "band-slide": BAND_SLIDE,

  // Iris
  "circle": IRIS_ROUND,
  "iris-round": IRIS_ROUND,
  "iris-box": IRIS_BOX,
  "iris-diamond": IRIS_DIAMOND,
  "iris-cross": IRIS_CROSS,

  // Zoom
  "cross-zoom": CROSS_ZOOM,

  // Page peel
  "page-peel": PAGE_PEEL,
  "page-turn": PAGE_TURN,

  // Film Impact — Animation
  "fi-block-motion": FI_BLOCK_MOTION,
  "fi-flip-motion": FI_FLIP_MOTION,
  "fi-fold-motion": FI_FOLD_MOTION,
  "fi-pop-motion": FI_POP_MOTION,
  "fi-pull-motion": FI_PULL_MOTION,
  "fi-spin-motion": FI_SPIN_MOTION,
  "fi-spring-motion": FI_SPRING_MOTION,
  "fi-typewriter-impact": FI_TYPEWRITER,

  // Film Impact — Distortions
  "fi-earthquake": FI_EARTHQUAKE,
  "fi-flicker": FI_FLICKER,
  "fi-glitch-2": FI_GLITCH_2,
  "fi-liquid-distortion": FI_LIQUID_DISTORTION,
  "fi-vhs-damage": FI_VHS_DAMAGE,

  // Film Impact — Essentials
  "fi-blur-to-color": FI_BLUR_TO_COLOR,
  "fi-burn-chroma": FI_BURN_CHROMA,
  "fi-chaos": FI_CHAOS,
  "fi-mosaic-impact": FI_MOSAIC_IMPACT,
  "fi-star-wipe-impact": FI_STAR_WIPE,
  "fi-stretch-impact": FI_STRETCH,

  // Film Impact — Lights & Blurs
  // Film Impact — Smart Tools
  "fi-motion-camera": FI_MOTION_CAMERA,
  "fi-motion-tween": FI_MOTION_TWEEN,
  "fi-shape-flow": FI_SHAPE_FLOW,

  // Film Impact — Transformers
  "fi-3d-roll": FI_3D_ROLL,
  "fi-3d-spin": FI_3D_SPIN,
  "fi-film-roll": FI_FILM_ROLL,
  "fi-louver": FI_LOUVER,
  "fi-mirror-impact": FI_MIRROR_IMPACT,
  "fi-page-peel-impact": FI_PAGE_PEEL_IMPACT,
  "fi-panel-wipe": FI_PANEL_WIPE,
  "fi-plateau-wipe": FI_PLATEAU_WIPE,
  "fi-slice": FI_SLICE,
  "fi-split-impact": FI_SPLIT_IMPACT,
  "fi-stretch-wipe": FI_STRETCH_WIPE,
  "fi-wave-impact": FI_WAVE,

  // Immersive Video (360°)
  "vr-chroma-leaks": VR_CHROMA_LEAKS,
  "vr-gradient-wipe": VR_GRADIENT_WIPE,
  "vr-iris-wipe": VR_IRIS_WIPE,
  "vr-random-blocks": VR_RANDOM_BLOCKS,
  "vr-spherical-blur": VR_SPHERICAL_BLUR,
};

export function getTransitionShader(kind: string): TransitionShaderDef | undefined {
  return TRANSITION_SHADERS[kind];
}

/** Check if a transition kind has a registered WebGL shader */
export function hasTransitionShader(kind: string): boolean {
  return kind in TRANSITION_SHADERS;
}

/** All registered transition kinds */
export const REGISTERED_TRANSITION_KINDS = Object.keys(TRANSITION_SHADERS);
