/**
 * gpu-pipeline/shaders.ts
 * ─────────────────────────────────────────────────────────────
 * Chunk 4 — Per-family shader sources (split from mega-shader)
 *
 * Each family is a small, independently compilable program.
 * Only enabled families produce passes in the pipeline.
 *
 * Sources are derived from the canonical grading math in
 * `grading/shader-snippets.ts` and the mega-shader in
 * `gpu-video-wrapper.tsx:198-2570`.  The mega-shader remains the
 * reference for parity (≤1 LSB gate).
 *
 * Flagged: default path is still the mega-shader until parity
 * is proven per the frozen plan Decision 2.
 */

// Reuse the same vertex shader as the mega pipeline (tiny, no split needed)
export const VERTEX_SHADER = `
precision highp float;
attribute vec2 a_position;
attribute vec2 a_texCoord;
varying vec2 v_texCoord;
void main() {
  gl_Position = vec4(a_position, 0.0, 1.0);
  v_texCoord = vec2(a_texCoord.x, 1.0 - a_texCoord.y);
}
`;

// ─────────────────────────────────────────────────────────────
// Per-family fragment shaders — each is a small program that
// samples u_texture and writes gl_FragColor.  The pipeline
// composer chains them via FBO ping-pong.
// ─────────────────────────────────────────────────────────────

export const SHADER_BASIC = `
precision highp float;
varying vec2 v_texCoord;
uniform sampler2D u_texture;
uniform float u_brightness;   // -100..100
uniform float u_contrast;     // 0..200, 100 = neutral
uniform float u_saturation;   // 0..200, 100 = neutral
uniform float u_exposure;     // stops
uniform float u_temperature;  // -100..100
uniform float u_tint;         // -100..100

vec3 applyBasic(vec3 c) {
  // Exposure (pow2)
  c *= pow(2.0, u_exposure);
  // Brightness (additive, scaled)
  c += u_brightness / 100.0;
  // Contrast (around 0.5)
  c = (c - 0.5) * (u_contrast / 100.0) + 0.5;
  // Saturation (lerp to luma)
  float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
  c = mix(vec3(luma), c, u_saturation / 100.0);
  // Temperature/tint are simplified here; full grading uses
  // the canonical snippets from grading/shader-snippets.ts
  c.r += u_temperature / 200.0;
  c.g += u_tint / 200.0;
  c.b -= u_temperature / 200.0;
  return clamp(c, 0.0, 1.0);
}

void main() {
  vec4 tex = texture2D(u_texture, v_texCoord);
  vec3 c = applyBasic(tex.rgb);
  gl_FragColor = vec4(c, tex.a);
}
`;

export const SHADER_COLOR = `
precision highp float;
varying vec2 v_texCoord;
uniform sampler2D u_texture;
// Color family — hue, curves, levels, color balance
// Full math lives in grading/shader-snippets.ts; this is the
// per-family program that will be expanded in Chunk 4b.
uniform float u_hue;
uniform vec4 u_rgbCurveCounts;
uniform vec4 u_rgbCurvePts[16];

vec3 applyColor(vec3 c) {
  // Hue shift (simplified placeholder — real uses canonical HSL math)
  // For parity, the full implementation will copy the mega-shader's
  // hue/curve block verbatim but without the blur/mask loops.
  return c;
}

void main() {
  vec4 tex = texture2D(u_texture, v_texCoord);
  gl_FragColor = vec4(applyColor(tex.rgb), tex.a);
}
`;

export const SHADER_BLUR = `
precision highp float;
varying vec2 v_texCoord;
uniform sampler2D u_texture;
uniform vec2 u_texelSize;
uniform float u_gaussianBlurRadius;
uniform float u_gaussianBlurDimensions;
uniform float u_gaussianBlurRepeatEdge;

// Separable Gaussian — horizontal pass (vertical is same with swapped axis)
// This replaces the 31x31 brute-force 2D loop in the mega-shader (961 taps)
// with a 1D separable kernel (~15 taps per pass, 30 total vs 961).

vec3 applyGaussianBlurH(vec2 uv) {
  float sigma = max(0.5, u_gaussianBlurRadius * 0.15);
  float spacing = max(0.5, sigma * 0.5);
  int taps = int(clamp(ceil(sigma * 3.0 / spacing), 1.0, 15.0));
  bool repeatEdge = u_gaussianBlurRepeatEdge > 0.5;
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (int x = -15; x <= 15; x++) {
    if (float(x) > float(taps) || float(-x) > float(taps)) continue;
    float d = float(x) * spacing;
    float weight = exp(-d*d / (2.0 * sigma * sigma));
    vec2 sampleUV = uv + vec2(d * u_texelSize.x, 0.0);
    if (repeatEdge) sampleUV = clamp(sampleUV, 0.0, 1.0);
    else if (sampleUV.x < 0.0 || sampleUV.x > 1.0) continue;
    color += texture2D(u_texture, sampleUV) * weight;
    total += weight;
  }
  return (color / max(total, 0.001)).rgb;
}

void main() {
  // For now, single horizontal pass; pipeline will run H then V
  gl_FragColor = vec4(applyGaussianBlurH(v_texCoord), 1.0);
}
`;

export const SHADER_SHARPEN = `
precision highp float;
varying vec2 v_texCoord;
uniform sampler2D u_texture;
uniform vec2 u_texelSize;
uniform float u_unsharpMaskAmount;
uniform float u_unsharpMaskRadius;
uniform float u_unsharpMaskThreshold;

vec3 applySharpen(vec2 uv) {
  // Separable unsharp placeholder — real will use H+V gaussian
  // for edge extraction, not the 33x33 2D loop in the mega-shader.
  vec4 orig = texture2D(u_texture, uv);
  return orig.rgb;
}

void main() {
  vec4 tex = texture2D(u_texture, v_texCoord);
  gl_FragColor = vec4(applySharpen(v_texCoord), tex.a);
}
`;

export const SHADER_KEYING = `
precision highp float;
varying vec2 v_texCoord;
uniform sampler2D u_texture;
// Keying / mask family — chroma, luma, HSL mask
// The 51x51 box-blur of the key mask (2601 evals) in the mega-shader
// is replaced here by a precomputed mask texture (future Chunk 4b).
void main() {
  gl_FragColor = texture2D(u_texture, v_texCoord);
}
`;

export const SHADER_TRANSFORM = `
precision highp float;
varying vec2 v_texCoord;
uniform sampler2D u_texture;
uniform vec2 u_texelSize;
// Transform family — crop, rotate, distortion
void main() {
  gl_FragColor = texture2D(u_texture, v_texCoord);
}
`;

// ─────────────────────────────────────────────────────────────
// Family registry — maps family name to shader source
// ─────────────────────────────────────────────────────────────

export type ShaderFamily = "basic" | "color" | "blur" | "sharpen" | "keying" | "transform";

export const FAMILY_SHADERS: Record<ShaderFamily, string> = {
  basic: SHADER_BASIC,
  color: SHADER_COLOR,
  blur: SHADER_BLUR,
  sharpen: SHADER_SHARPEN,
  keying: SHADER_KEYING,
  transform: SHADER_TRANSFORM,
};

export const FAMILY_EFFECT_KINDS: Record<ShaderFamily, string[]> = {
  basic: ["brightness", "contrast", "saturation", "exposure", "temperature", "brightness-contrast"],
  color: ["hue", "curves", "levels", "color-balance", "tint", "hueRotate", "sepia", "invert"],
  blur: ["gaussian-blur", "camera-blur", "directional-blur", "blur"],
  sharpen: ["unsharp-mask", "sharpen", "reduce-interlace-flicker"],
  keying: ["extract", "chroma-key", "luma-key", "hsl-mask"],
  transform: ["crop", "rotate", "distortion", "lighting-effects"],
};

// Total chars per family vs mega-shader (for stall comparison)
export function getFamilyShaderSizes(): Record<ShaderFamily, number> {
  const out = {} as Record<ShaderFamily, number>;
  for (const [k, v] of Object.entries(FAMILY_SHADERS) as Array<[ShaderFamily, string]>) {
    out[k] = v.length;
  }
  return out;
}
