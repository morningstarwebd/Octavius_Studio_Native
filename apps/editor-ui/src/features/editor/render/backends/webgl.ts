/**
 * webgl.ts
 * ─────────────────────────────────────────────────────────────
 * WebGL rendering backend for the compositor.
 * Handles shader compilation, texture management,
 * and frame rendering.
 */

import type {
  RenderSize,
  RenderNode,
  EffectPass,
  BackendCapabilities,
  RenderFrameResult,
} from "../render-types";
import { webglTracker } from "../webgl-tracker";

export interface WebGLContext {
  canvas: HTMLCanvasElement;
  gl: WebGL2RenderingContext;
  program: WebGLProgram | null;
  vao: WebGLVertexArrayObject | null;
  framebuffer: WebGLFramebuffer | null;
  textures: Map<string, WebGLTexture>;
  buffers: Map<string, WebGLBuffer>;
}

interface ShaderUniforms {
  uTime: WebGLUniformLocation | null;
  uResolution: WebGLUniformLocation | null;
  uTransform: WebGLUniformLocation | null;
  uOpacity: WebGLUniformLocation | null;
  uEffectParams: Record<string, WebGLUniformLocation>;
}

const VERTEX_SHADER = `#version 300 es
precision highp float;

in vec2 aPosition;
in vec2 aTexCoord;

out vec2 vTexCoord;

uniform vec4 uTransform;
uniform vec2 uResolution;

void main() {
  vec2 pos = aPosition;
  vec2 scale = uResolution / uResolution;
  
  pos = pos * scale;
  
  float tx = uTransform.x;
  float ty = uTransform.y;
  pos += vec2(tx, ty);
  
  vTexCoord = aTexCoord;
  gl_Position = vec4(pos, 0.0, 1.0);
}
`;

const FRAGMENT_SHADER = `#version 300 es
precision highp float;

in vec2 vTexCoord;

uniform sampler2D uTexture;
uniform float uOpacity;
uniform int uEffectCount;
uniform float uEffectParams[64];

out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  color.a *= uOpacity;
  fragColor = color;
}
`;

const EFFECT_SHADERS: Record<string, string> = {
  "gaussian-blur": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uBlurRadius;
out vec4 fragColor;
void main() {
  vec2 texelSize = 1.0 / vec2(textureSize(uTexture, 0));
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (float x = -4.0; x <= 4.0; x += 1.0) {
    for (float y = -4.0; y <= 4.0; y += 1.0) {
      float weight = exp(-(x*x + y*y) / (2.0 * uBlurRadius * uBlurRadius));
      color += texture(uTexture, vTexCoord + vec2(x, y) * texelSize * uBlurRadius) * weight;
      total += weight;
    }
  }
  fragColor = color / total;
}`,
  "camera-blur": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uBlurPercent;
out vec4 fragColor;
void main() {
  vec2 texelSize = 1.0 / vec2(textureSize(uTexture, 0));
  float radius = uBlurPercent * 0.1;
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (float x = -6.0; x <= 6.0; x += 1.0) {
    for (float y = -6.0; y <= 6.0; y += 1.0) {
      float dist = length(vec2(x, y));
      if (dist > radius) continue;
      float weight = 1.0 - dist / radius;
      color += texture(uTexture, vTexCoord + vec2(x, y) * texelSize * radius) * weight;
      total += weight;
    }
  }
  fragColor = color / max(total, 0.001);
}`,
  "directional-blur": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uAngle;
uniform float uBlurLength;
out vec4 fragColor;
void main() {
  vec2 texelSize = 1.0 / vec2(textureSize(uTexture, 0));
  float angleRad = uAngle * 3.14159 / 180.0;
  vec2 dir = vec2(cos(angleRad), sin(angleRad));
  float samples = clamp(uBlurLength * 0.5, 1.0, 20.0);
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (float i = -samples; i <= samples; i += 1.0) {
    float weight = 1.0 - abs(i) / (samples + 1.0);
    color += texture(uTexture, vTexCoord + dir * i * texelSize * uBlurLength * 0.05) * weight;
    total += weight;
  }
  fragColor = color / total;
}`,
  "reduce-interlace-flicker": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uSoftness;
out vec4 fragColor;
void main() {
  vec2 texelSize = 1.0 / vec2(textureSize(uTexture, 0));
  float radius = uSoftness * 0.02;
  vec4 color = texture(uTexture, vTexCoord);
  vec4 above = texture(uTexture, vTexCoord + vec2(0.0, texelSize.y * radius));
  vec4 below = texture(uTexture, vTexCoord - vec2(0.0, texelSize.y * radius));
  fragColor = mix(color, (above + below) * 0.5, 0.5);
}`,
  "unsharp-mask": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uAmount;
uniform float uRadius;
uniform float uThreshold;
out vec4 fragColor;
void main() {
  vec2 texelSize = 1.0 / vec2(textureSize(uTexture, 0));
  vec4 color = texture(uTexture, vTexCoord);
  float r = max(1.0, uRadius);
  vec4 blurred = vec4(0.0);
  float total = 0.0;
  for (float x = -2.0; x <= 2.0; x += 1.0) {
    for (float y = -2.0; y <= 2.0; y += 1.0) {
      float weight = exp(-(x*x + y*y) / (2.0 * r * r));
      blurred += texture(uTexture, vTexCoord + vec2(x, y) * texelSize * r) * weight;
      total += weight;
    }
  }
  blurred /= total;
  vec3 diff = color.rgb - blurred.rgb;
  float thresholdMask = smoothstep(0.0, uThreshold / 255.0, abs(diff.r) + abs(diff.g) + abs(diff.b));
  vec3 sharpened = color.rgb + diff * (uAmount * 0.01) * thresholdMask;
  fragColor = vec4(clamp(sharpened, 0.0, 1.0), color.a);
}`,
  brightness: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uBrightness;
out vec4 fragColor;
void main() {
  vec4 color = texture(uTexture, vTexCoord);
  fragColor = vec4(color.rgb * uBrightness, color.a);
}`,
  contrast: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uContrast;
out vec4 fragColor;
void main() {
  vec4 color = texture(uTexture, vTexCoord);
  vec3 adjusted = (color.rgb - 0.5) * uContrast + 0.5;
  fragColor = vec4(adjusted, color.a);
}`,
  saturation: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uSaturation;
out vec4 fragColor;
void main() {
  vec4 color = texture(uTexture, vTexCoord);
  float gray = dot(color.rgb, vec3(0.299, 0.587, 0.114));
  vec3 saturated = mix(vec3(gray), color.rgb, uSaturation);
  fragColor = vec4(saturated, color.a);
}`,
  hueRotate: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uHue;
out vec4 fragColor;
void main() {
  vec4 color = texture(uTexture, vTexCoord);
  float angle = uHue * 3.14159 / 180.0;
  float c = cos(angle);
  float s = sin(angle);
  mat3 rot = mat3(
    0.213 + 0.787 * c - 0.213 * s, 0.715 - 0.715 * c - 0.715 * s, 0.072 - 0.072 * c + 0.928 * s,
    0.213 - 0.213 * c + 0.143 * s, 0.715 + 0.285 * c + 0.140 * s, 0.072 - 0.072 * c - 0.283 * s,
    0.213 - 0.213 * c - 0.787 * s, 0.715 - 0.715 * c + 0.715 * s, 0.072 + 0.928 * c + 0.072 * s
  );
  fragColor = vec4(rot * color.rgb, color.a);
}`,
  blur: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uBlur;
out vec4 fragColor;
void main() {
  vec2 texelSize = 1.0 / vec2(textureSize(uTexture, 0));
  vec4 color = vec4(0.0);
  int samples = int(uBlur) * 2 + 1;
  float total = float(samples * samples);
  for (int x = 0; x < 10; x++) {
    if (x >= samples) break;
    for (int y = 0; y < 10; y++) {
      if (y >= samples) break;
      vec2 offset = vec2(float(x) - float(samples)/2.0, float(y) - float(samples)/2.0);
      color += texture(uTexture, vTexCoord + offset * texelSize * uBlur);
    }
  }
  fragColor = color / total;
}`,
  invert: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
out vec4 fragColor;
void main() {
  vec4 color = texture(uTexture, vTexCoord);
  fragColor = vec4(1.0 - color.rgb, color.a);
}`,
  sepia: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uAmount;
out vec4 fragColor;
void main() {
  vec4 color = texture(uTexture, vTexCoord);
  vec3 sepia = vec3(
    dot(color.rgb, vec3(0.393, 0.769, 0.189)),
    dot(color.rgb, vec3(0.349, 0.686, 0.168)),
    dot(color.rgb, vec3(0.272, 0.534, 0.131))
  );
  fragColor = vec4(mix(color.rgb, sepia, uAmount), color.a);
}`,
  sharpen: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uSharpenAmount;
uniform vec2 uTexelSize;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  vec3 left = texture(uTexture, vTexCoord - vec2(uTexelSize.x * 2.0, 0.0)).rgb;
  vec3 right = texture(uTexture, vTexCoord + vec2(uTexelSize.x * 2.0, 0.0)).rgb;
  vec3 top = texture(uTexture, vTexCoord - vec2(0.0, uTexelSize.y * 2.0)).rgb;
  vec3 bottom = texture(uTexture, vTexCoord + vec2(0.0, uTexelSize.y * 2.0)).rgb;
  vec3 laplacian = color.rgb - (left + right + top + bottom) * 0.25;
  float amount = uSharpenAmount * 0.1;
  fragColor = vec4(clamp(color.rgb + laplacian * amount, 0.0, 1.0), color.a);
}`,
  extract: `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uBlackInput;
uniform float uWhiteInput;
uniform float uSoftness;
uniform float uInvert;
out vec4 fragColor;

float extractSmoothstep(float edge0, float edge1, float x) {
  if (edge0 >= edge1) return step(edge0, x);
  float t = clamp((x - edge0) / (edge1 - edge0), 0.0, 1.0);
  return t * t * (3.0 - 2.0 * t);
}

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  float L = dot(color.rgb, vec3(0.299, 0.587, 0.114));
  vec3 gray = vec3(L);
  float B = uBlackInput / 255.0;
  float W = uWhiteInput / 255.0;
  float S = uSoftness / 200.0;
  float alpha;
  if (S > 0.0001) {
    float lowMask = extractSmoothstep(B - S, B + S, L);
    float highMask = 1.0 - extractSmoothstep(W - S, W + S, L);
    alpha = lowMask * highMask;
  } else {
    alpha = step(B, L) * (1.0 - step(W, L));
  }
  if (uInvert > 0.5) {
    alpha = 1.0 - alpha;
  }
  fragColor = vec4(gray * alpha, color.a);
}`,

  // ============================================
  // COLOR GRADING SHADERS (GPU-only pipeline)
  // ============================================

  // Basic Correction: exposure, contrast, highlights, shadows, whites, blacks
  "lumetri-basic": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uExposure;
uniform float uContrast;
uniform float uHighlights;
uniform float uShadows;
uniform float uWhites;
uniform float uBlacks;
uniform float uSaturation;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  
  // Exposure
  color.rgb *= pow(2.0, uExposure);
  
  // Contrast (around middle gray)
  color.rgb = (color.rgb - 0.5) * uContrast + 0.5;
  
  // Luminance for highlights/shadows
  float luma = dot(color.rgb, vec3(0.299, 0.587, 0.114));
  
  // Highlights adjustment
  float highlightMask = smoothstep(0.5, 1.0, luma);
  color.rgb += uHighlights * highlightMask;
  
  // Shadows adjustment
  float shadowMask = 1.0 - smoothstep(0.0, 0.5, luma);
  color.rgb += uShadows * shadowMask;
  
  // Whites / Blacks
  color.rgb = color.rgb + uWhites * smoothstep(0.8, 1.0, luma) - uBlacks * (1.0 - smoothstep(0.0, 0.2, luma));
  
  // Saturation
  float gray = luma;
  color.rgb = mix(vec3(gray), color.rgb, uSaturation);
  
  fragColor = vec4(clamp(color.rgb, 0.0, 1.0), color.a);
}`,

  // Color Wheels: shadows/midtones/highlights with per-channel color
  "lumetri-wheels": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform vec3 uShadows;
uniform vec3 uMidtones;
uniform vec3 uHighlights;
uniform float uShadowsAmount;
uniform float uMidtonesAmount;
uniform float uHighlightsAmount;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  float luma = dot(color.rgb, vec3(0.299, 0.587, 0.114));
  
  // Shadow weight: dark areas
  float shadowW = 1.0 - smoothstep(0.0, 0.5, luma);
  // Highlight weight: bright areas
  float highlightW = smoothstep(0.5, 1.0, luma);
  // Midtone weight: everything else
  float midW = 1.0 - shadowW - highlightW;
  
  // Apply amounts
  shadowW *= uShadowsAmount;
  midW *= uMidtonesAmount;
  highlightW *= uHighlightsAmount;
  
  // Add color shifts weighted by tonal range
  color.rgb += uShadows * shadowW;
  color.rgb += uMidtones * midW;
  color.rgb += uHighlights * highlightW;
  
  fragColor = vec4(clamp(color.rgb, 0.0, 1.0), color.a);
}`,

  // Curves: RGB curve remapping (expects 1D LUT texture)
  "lumetri-curves": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform sampler2D uCurveLUT;
uniform bool uEnabled;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  if (!uEnabled) {
    fragColor = color;
    return;
  }
  
  // Sample curve LUT (R at 0.125, G at 0.375, B at 0.625, Master at 0.875)
  float r = texture(uCurveLUT, vec2(color.r, 0.125)).r;
  float g = texture(uCurveLUT, vec2(color.g, 0.375)).r;
  float b = texture(uCurveLUT, vec2(color.b, 0.625)).r;
  float master = texture(uCurveLUT, vec2((r + g + b) / 3.0, 0.875)).r;
  
  fragColor = vec4(master, master, master, color.a);
}`,

  // Vignette: edge darkening
  "lumetri-vignette": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform float uAmount;
uniform float uMidpoint;
uniform float uRoundness;
uniform float uFeather;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  
  // Distance from center
  vec2 uv = vTexCoord * 2.0 - 1.0;
  float dist = length(uv * vec2(1.0, uRoundness));
  
  // Apply vignette
  float vignette = smoothstep(uMidpoint, uMidpoint - uFeather, dist);
  float effect = uAmount * (1.0 - vignette);
  
  // Apply darkening or lightening
  color.rgb *= (1.0 - effect);
  
  fragColor = vec4(clamp(color.rgb, 0.0, 1.0), color.a);
}`,

  // Linearization: sRGB to linear
  "lumetri-to-linear": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  // Approximate sRGB to linear
  color.rgb = pow(color.rgb, vec3(2.2));
  fragColor = color;
}`,

  // Gamma encoding: linear to sRGB
  "lumetri-to-gamma": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  // Approximate linear to sRGB
  color.rgb = pow(color.rgb, vec3(1.0 / 2.2));
  fragColor = color;
}`,

  // HSL Secondary: targeted hue/saturation adjustment
  "lumetri-hsl-secondary": `#version 300 es
  precision highp float;
  in vec2 vTexCoord;
  uniform sampler2D uTexture;
  uniform vec2 uResolution;          // width, height in pixels (for mask blur)
  uniform float uHueMin;             // 0-360 (or higher for wraparound)
  uniform float uHueMax;             // 0-360
  uniform float uSatMin;             // 0-100
  uniform float uSatMax;             // 0-100
  uniform float uLumMin;             // 0-100
  uniform float uLumMax;             // 0-100
  uniform vec3 uCorrectionColor;     // -100..100 each (R/G/B wheel offset)
  uniform float uCorrectionTemp;     // -100..100
  uniform float uCorrectionTint;     // -100..100
  uniform float uCorrectionContrast; // -100..100
  uniform float uCorrectionSaturation; // -100..100
  uniform float uCorrectionSharpen;  // 0..100
  uniform float uDenoise;            // 0..100
  uniform float uBlur;               // 0..100
  uniform bool  uShowMask;           // preview the mask instead of correction
  uniform int   uColorOrGray;        // 0 = color, 1 = gray, 2 = colored (tinted with the Set key color)
  uniform vec3  uKeyColor;          // RGB of the sampled Set / Add color, used by the Colored preview
  uniform bool  uInvertMask;
  out vec4 fragColor;

  // ---- HSL conversion ----
  vec3 rgb2hsl(vec3 c) {
    c = clamp(c, 0.0, 1.0);
    float maxC = max(max(c.r, c.g), c.b);
    float minC = min(min(c.r, c.g), c.b);
    float l = (maxC + minC) * 0.5;
    if (maxC == minC) return vec3(0.0, 0.0, l);
    float d = maxC - minC;
    float s = l > 0.5 ? d / (2.0 - maxC - minC) : d / (maxC + minC);
    float h;
    if (maxC == c.r) h = ((c.g - c.b) / d + (c.g < c.b ? 6.0 : 0.0)) / 6.0;
    else if (maxC == c.g) h = ((c.b - c.r) / d + 2.0) / 6.0;
    else h = ((c.r - c.g) / d + 4.0) / 6.0;
    return vec3(h, s, l);
  }

  float hue2rgb(float p, float q, float t) {
    if (t < 0.0) t += 1.0;
    if (t > 1.0) t -= 1.0;
    if (t < 1.0/6.0) return p + (q - p) * 6.0 * t;
    if (t < 1.0/2.0) return q;
    if (t < 2.0/3.0) return p + (q - p) * (2.0/3.0 - t) * 6.0;
    return p;
  }

  vec3 hsl2rgb(vec3 hsl) {
    if (hsl.y == 0.0) return vec3(hsl.z);
    float q = hsl.z < 0.5 ? hsl.z * (1.0 + hsl.y) : hsl.z + hsl.y - hsl.z * hsl.y;
    float p = 2.0 * hsl.z - q;
    return vec3(hue2rgb(p, q, hsl.x + 1.0/3.0), hue2rgb(p, q, hsl.x), hue2rgb(p, q, hsl.x - 1.0/3.0));
  }

  // ---- Mask building ----
  // Circular hue match with smoothstep feathering. Hue values are
  // expected in 0..1 (0..360 degrees / 360).
  // Soft range: 0 outside the outer edge, 1 inside the inner edge,
  // smoothstep in between.
  float softRange(float v, float lo, float hi, float feather) {
    float width = max(hi - lo, 0.0001);
    float f = clamp(feather, 0.0, 0.49) * width;
    return smoothstep(lo - f, lo, v) * (1.0 - smoothstep(hi, hi + f, v));
  }

  // Circular soft range for hue. Wraps around 1.0/0.0 boundary.
  float softRangeHue(float h, float lo, float hi, float feather) {
    // Convert to 0..1 space
    lo = mod(lo, 1.0);
    hi = mod(hi, 1.0);
    float width = hi - lo;
    // Feather is a fraction of the actual width (not full circle)
    float f = clamp(feather, 0.0, 0.49) * max(abs(width), 0.0001);
    if (width >= 0.0) {
      return smoothstep(lo - f, lo, h) * (1.0 - smoothstep(hi, hi + f, h));
    } else {
      // Wraparound: pixel is selected if h >= lo OR h <= hi
      // For wraparound the feather applies to each edge independently.
      float upper = smoothstep(lo - f, lo, h);          // h entering from below lo (high end)
      float lower = 1.0 - smoothstep(hi, hi + f, h);   // h leaving above hi (low end)
      return max(upper, lower);
    }
  }

  // Sample the mask (Mh * Ms * Ml) at a given texel. Doing the
  // computation in a function lets the denoise / blur passes re-use it
  // without duplicating the softRange logic.
  float sampleMask(vec2 uv) {
    vec3 c = texture(uTexture, uv).rgb;
    vec3 hsl = rgb2hsl(c);
    // Rec.709 luma is what Premiere uses for the L slider, not HSL L.
    float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    float mh = softRangeHue(hsl.x, uHueMin / 360.0, uHueMax / 360.0, 0.15);
    float ms = softRange(hsl.y, uSatMin / 100.0, uSatMax / 100.0, 0.15);
    float ml = softRange(luma, uLumMin / 100.0, uLumMax / 100.0, 0.15);
    return mh * ms * ml;
  }

  // ---- Mask cleanup: denoise (median-ish) and blur (gaussian-ish) ----
  // Both are done as 3x3 box passes whose radius is driven by uDenoise /
  // uBlur. uDenoise suppresses single-pixel outliers (small radius, 1-2
  // pixels). uBlur softens the whole selection edge (larger radius, up
  // to ~5 pixels). We just average a small neighbourhood weighted by the
  // radius; the box kernel is enough to remove speckle and feather
  // edges for typical 0..100 values.
  float sampleCleanedMask(vec2 uv, float radius) {
    if (radius <= 0.5) return sampleMask(uv);
    // 9-tap separable box average. Cheap and good enough for masking.
    vec2 px = 1.0 / uResolution;
    float r = radius;
    float sum = 0.0;
    sum += sampleMask(uv + vec2(-r, -r) * px);
    sum += sampleMask(uv + vec2( 0.0, -r) * px);
    sum += sampleMask(uv + vec2( r, -r) * px);
    sum += sampleMask(uv + vec2(-r,  0.0) * px);
    sum += sampleMask(uv);
    sum += sampleMask(uv + vec2( r,  0.0) * px);
    sum += sampleMask(uv + vec2(-r,  r) * px);
    sum += sampleMask(uv + vec2( 0.0,  r) * px);
    sum += sampleMask(uv + vec2( r,  r) * px);
    return sum / 9.0;
  }

  // ---- Color corrections ----
  // Apply a "color wheel" offset. The wheel is a 2D vector that, in
  // chroma space, points toward a target hue. The simplest
  // production-grade implementation is to convert the pixel to HSL, add
  // a hue shift (r,g,b of uCorrectionColor drive the amount), then
  // return to RGB. The + sign on the slider value rotates toward the
  // hue indicated by that channel; 0 leaves the pixel alone.
  vec3 applyColorWheel(vec3 color, vec3 wheel) {
    if (wheel.r == 0.0 && wheel.g == 0.0 && wheel.b == 0.0) return color;
    vec3 hsl = rgb2hsl(color);
    // Map wheel values (-100..100) to small hue offsets. The factor
    // 0.003 means a +100 slider fully rotates hue by 108 degrees.
    float hueShift = (wheel.r - wheel.g) * 0.003;
    hsl.x = mod(hsl.x + hueShift + 1.0, 1.0);
    // Saturation tweak: positive wheel.r pushes saturation up,
    // positive wheel.g pushes it down. Keep the relationship small.
    hsl.y = clamp(hsl.y * (1.0 + (wheel.r + wheel.b) * 0.002), 0.0, 1.0);
    return hsl2rgb(hsl);
  }

  // Temperature: warmer => +R -B. -100..100 -> -0.10..+0.10 added to R,
  // opposite on B. The amount is scaled to keep mid-grays anchored.
  vec3 applyTemperature(vec3 color, float t) {
    if (t == 0.0) return color;
    float k = t * 0.0010;
    return clamp(vec3(color.r + k, color.g, color.b - k), 0.0, 1.0);
  }

  // Tint: + = magenta (R+B), - = green (G). Same scale as temp.
  vec3 applyTint(vec3 color, float t) {
    if (t == 0.0) return color;
    float k = t * 0.0010;
    return clamp(vec3(color.r + k * 0.5, color.g - k, color.b + k * 0.5), 0.0, 1.0);
  }

  // Contrast with pivot at 0.5: out = (in - 0.5) * c + 0.5.
  // c = 1 + slider/100 so c=0..2 across the slider range.
  vec3 applyContrast(vec3 color, float c) {
    if (c == 0.0) return color;
    float k = 1.0 + c * 0.01;
    return (color - 0.5) * k + 0.5;
  }

  // Saturation: blend toward luma. s=0 => grayscale, s=100 => x2.
  vec3 applySaturation(vec3 color, float s) {
    if (s == 0.0) return color;
    float gray = dot(color, vec3(0.2126, 0.7152, 0.0722));
    float k = 1.0 + s * 0.01;
    return mix(vec3(gray), color, k);
  }

  // Unsharp-mask sharpen: 4-tap cross difference. The amount is
  // normalized so that 100 means a strong but not destructive sharpen.
  vec3 applySharpen(vec3 color, vec2 uv, float amount) {
    if (amount <= 0.0) return color;
    vec2 px = 1.0 / uResolution;
    vec3 n = texture(uTexture, uv + vec2( 0.0, -px.y)).rgb;
    vec3 s = texture(uTexture, uv + vec2( 0.0,  px.y)).rgb;
    vec3 e = texture(uTexture, uv + vec2( px.x, 0.0)).rgb;
    vec3 w = texture(uTexture, uv + vec2(-px.x, 0.0)).rgb;
    vec3 blur = (n + s + e + w) * 0.25;
    vec3 detail = color - blur;
    float k = amount * 0.005;
    return clamp(color + detail * k, 0.0, 1.0);
  }

  void main() {
    vec2 uv = vTexCoord;
    vec4 srcTex = texture(uTexture, uv);
    vec3 original = srcTex.rgb;

    // --- Step 1: Build the key mask from HSL ranges ---
    float key = sampleMask(uv);
    if (uInvertMask) key = 1.0 - key;

    // --- Step 2: Denoise (small radius) and Blur (larger radius) ---
    // Denoise removes isolated single-pixel noise; blur feathers edges.
    // We run a 3x3 box pass for each; the radius (in pixels) is
    // derived from the slider value (0..100 -> 0..~5 px).
    float denoiseRadius = floor(uDenoise * 0.05);  // 0..5
    float blurRadius    = floor(uBlur    * 0.05);  // 0..5
    float mask = sampleCleanedMask(uv, denoiseRadius + blurRadius);

    // --- Step 3: Apply corrections only where mask > 0 ---
    // The full correction pipeline runs unconditionally; the mask
    // modulates how much of the correction is mixed in.
    vec3 corrected = applyColorWheel(original, uCorrectionColor);
    corrected = applyTemperature(corrected, uCorrectionTemp);
    corrected = applyTint(corrected, uCorrectionTint);
    corrected = applyContrast(corrected, uCorrectionContrast);
    corrected = applySharpen(corrected, uv, uCorrectionSharpen);
    corrected = applySaturation(corrected, uCorrectionSaturation);

    // --- Step 4: Blend using mask ---
    vec3 outColor = mix(original, corrected, mask);

    // --- Step 5: Mask preview ---
    if (uShowMask) {
      if (uColorOrGray == 2) {
        // Colored: tint the masked area with the Set/Add key
        // color. This is what the user picked with the eyedropper,
        // so they can verify "yes, this is the color I meant to key"
        // without having to interpret a grayscale mask.
        outColor = mix(vec3(0.05), uKeyColor, mask);
      } else if (uColorOrGray == 1) {
        // Gray: pure mask in grayscale
        outColor = vec3(mask);
      } else {
        // Color: original pixels dimmed by (1 - mask), selected
        // pixels shown in their natural colors. This is the standard
        // "color" preview in Premiere / Resolve.
        outColor = mix(vec3(0.05), original, mask);
      }
    }

    fragColor = vec4(clamp(outColor, 0.0, 1.0), srcTex.a);
  }`,
  // LUT 3D: trilinear interpolation for look-up tables
  "lumetri-lut": `#version 300 es
precision highp float;
in vec2 vTexCoord;
uniform sampler2D uTexture;
uniform sampler2D uLUT;
uniform float uLUTSize;
uniform float uIntensity;
out vec4 fragColor;

void main() {
  vec4 color = texture(uTexture, vTexCoord);
  
  // 3D LUT lookup stored as 2D texture
  float blueSlice = color.b * (uLUTSize - 1.0);
  float blueSliceFloor = floor(blueSlice);
  float blueSliceCeil = ceil(blueSlice);
  float blueFrac = blueSlice - blueSliceFloor;
  
  vec2 quad1 = vec2((blueSliceFloor + color.r) / uLUTSize, color.g);
  vec2 quad2 = vec2((blueSliceCeil + color.r) / uLUTSize, color.g);
  
  vec3 lutColor1 = texture(uLUT, quad1).rgb;
  vec3 lutColor2 = texture(uLUT, quad2).rgb;
  vec3 lutColor = mix(lutColor1, lutColor2, blueFrac);
  
  // Mix with original based on intensity
  vec3 result = mix(color.rgb, lutColor, uIntensity);
  fragColor = vec4(result, color.a);
}`,
};

export class WebGLBackend {
  private context: WebGLContext | null = null;
  private capabilities: BackendCapabilities | null = null;
  private currentProgram: WebGLProgram | null = null;
  private uniforms: ShaderUniforms | null = null;
  private effectPrograms: Map<string, WebGLProgram> | null = null;
  private lastOutputTexture: WebGLTexture | null = null;

  async initialize(canvas: HTMLCanvasElement): Promise<boolean> {
    const gl = canvas.getContext("webgl2", {
      alpha: true,
      premultipliedAlpha: false,
      antialias: true,
      preserveDrawingBuffer: true,
    });

    if (!gl) {
      console.error("WebGL2 not supported");
      return false;
    }

    // Register context for diagnostic tracking
    webglTracker.registerContext({ gl, canvas, label: "backend" });

    this.capabilities = await this.detectCapabilities(gl);

    this.context = {
      canvas,
      gl,
      program: null,
      vao: null,
      framebuffer: null,
      textures: new Map(),
      buffers: new Map(),
    };

    this.effectPrograms = new Map();
    this.currentProgram = null;
    this.lastOutputTexture = null;

    this.setupGeometry(gl);
    this.currentProgram = this.createProgram(VERTEX_SHADER, FRAGMENT_SHADER);

    if (this.currentProgram) {
      this.uniforms = this.getUniformLocations(gl, this.currentProgram);
    }

    return true;
  }

  private async detectCapabilities(gl: WebGL2RenderingContext): Promise<BackendCapabilities> {
    const maxTextureSize = gl.getParameter(gl.MAX_TEXTURE_SIZE);
    const maxVertexTextures = gl.getParameter(gl.MAX_VERTEX_TEXTURE_IMAGE_UNITS);
    const maxFragmentTextures = gl.getParameter(gl.MAX_TEXTURE_IMAGE_UNITS);

    const ext = gl.getExtension("EXT_color_buffer_float");
    const floatTextures = !!gl.getExtension("OES_texture_float");
    const halfFloatTextures = !!gl.getExtension("OES_texture_half_float");

    return {
      webgl: true,
      webgl2: true,
      webgpu: false,
      maxTextureSize,
      maxVertexTextures,
      maxFragmentTextures,
      supportsFloatTextures: floatTextures,
      supportsHalfFloatTextures: halfFloatTextures,
      shaderPrecision: "highp",
    };
  }

  private setupGeometry(gl: WebGL2RenderingContext): void {
    const positions = new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]);
    const texCoords = new Float32Array([0, 1, 1, 1, 0, 0, 1, 0]);

    const posBuffer = gl.createBuffer();
    webglTracker.trackCreate("buffers", "backend");
    gl.bindBuffer(gl.ARRAY_BUFFER, posBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, positions, gl.STATIC_DRAW);
    this.context?.buffers.set("position", posBuffer);

    const texBuffer = gl.createBuffer();
    webglTracker.trackCreate("buffers", "backend");
    gl.bindBuffer(gl.ARRAY_BUFFER, texBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, texCoords, gl.STATIC_DRAW);
    this.context?.buffers.set("texCoord", texBuffer);

    const vao = gl.createVertexArray();
    webglTracker.trackCreate("vaos", "backend");
    gl.bindVertexArray(vao);

    gl.bindBuffer(gl.ARRAY_BUFFER, posBuffer);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

    gl.bindBuffer(gl.ARRAY_BUFFER, texBuffer);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 0, 0);

    this.context!.vao = vao;
  }

  private createProgram(vertexSrc: string, fragmentSrc: string): WebGLProgram | null {
    if (!this.context) return null;

    const gl = this.context.gl;

    const vertexShader = this.compileShader(gl.VERTEX_SHADER, vertexSrc);
    const fragmentShader = this.compileShader(gl.FRAGMENT_SHADER, fragmentSrc);

    if (!vertexShader || !fragmentShader) return null;

    const program = gl.createProgram();
    if (!program) return null;

    gl.attachShader(program, vertexShader);
    gl.attachShader(program, fragmentShader);
    gl.linkProgram(program);

    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error("Program link error:", gl.getProgramInfoLog(program));
      return null;
    }

    webglTracker.trackCreate("programs", "backend");
    return program;
  }

  private compileShader(type: number, source: string): WebGLShader | null {
    if (!this.context) return null;

    const gl = this.context.gl;
    const shader = gl.createShader(type);
    if (!shader) return null;

    gl.shaderSource(shader, source);
    gl.compileShader(shader);

    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      console.error("Shader compile error:", gl.getShaderInfoLog(shader));
      gl.deleteShader(shader);
      return null;
    }

    webglTracker.trackCreate("shaders", "backend");
    return shader;
  }

  private getUniformLocations(
    gl: WebGL2RenderingContext,
    program: WebGLProgram
  ): ShaderUniforms {
    return {
      uTime: gl.getUniformLocation(program, "uTime"),
      uResolution: gl.getUniformLocation(program, "uResolution"),
      uTransform: gl.getUniformLocation(program, "uTransform"),
      uOpacity: gl.getUniformLocation(program, "uOpacity"),
      uEffectParams: {},
    };
  }

  createTexture(
    source: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement | ImageData
  ): WebGLTexture | null {
    if (!this.context) return null;

    const gl = this.context.gl;
    const texture = gl.createTexture();
    if (!texture) return null;
    webglTracker.trackCreate("textures", "backend");

    gl.bindTexture(gl.TEXTURE_2D, texture);

    if (source instanceof ImageData) {
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        source.width,
        source.height,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        source.data
      );
    } else if (source instanceof HTMLCanvasElement) {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
    } else {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
    }

    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

    return texture;
  }

  private applyEffect(effect: EffectPass, gl: WebGL2RenderingContext): void {
    const shader = EFFECT_SHADERS[effect.effectKind];
    if (!shader) return;

    const effectProgram = this.createProgram(VERTEX_SHADER, shader);
    if (!effectProgram) return;

    gl.useProgram(effectProgram);

    const params = effect.params;
    for (const [key, value] of Object.entries(params)) {
      const loc = gl.getUniformLocation(effectProgram, `u${key.charAt(0).toUpperCase()}${key.slice(1)}`);
      if (loc) {
        if (typeof value === "number") {
          gl.uniform1f(loc, value);
        }
      }
    }
  }

  /**
   * Apply a single effect pass to an input texture (EffectExecutor fallback
   * path). Public boundary over the private ping-pong renderNode pipeline.
   */
  applyEffectPass(
    effect: RenderNode["effects"][number],
    inputTexture: WebGLTexture,
    size: RenderSize
  ): WebGLTexture | null {
    return this.renderNode(
      {
        id: effect.id,
        type: "effect",
        effects: [effect],
        transform: {
          positionX: 0,
          positionY: 0,
          scaleX: 100,
          scaleY: 100,
          rotation: 0,
          anchorX: 50,
          anchorY: 50,
        },
        opacity: { opacity: 100, blendMode: "normal" },
        trim: { start: 0, end: 0, offset: 0 },
        trackId: "",
      },
      inputTexture,
      size
    );
  }

  private renderNode(
    node: RenderNode,
    inputTexture: WebGLTexture,
    size: RenderSize
  ): WebGLTexture | null {
    if (!this.context || !this.currentProgram) return null;

    const gl = this.context.gl;

    // Ping-pong rendering: apply effects in sequence
    let currentTexture = inputTexture;
    let previousTexture: WebGLTexture | null = null;
    let outputTexture = this.createRenderTarget(size);

    for (let i = 0; i < node.effects.length; i++) {
      const effect = node.effects[i];
      if (!effect.enabled) continue;

      // Create target for this pass
      const targetTexture = this.createRenderTarget(size);
      if (!targetTexture) return previousTexture || outputTexture;

      // Render effect pass from current to target
      this.drawEffectPass(effect, currentTexture, targetTexture, size);

      // If we had a previous intermediate texture, clean it up
      if (previousTexture && previousTexture !== inputTexture) {
        gl.deleteTexture(previousTexture);
      }

      // Ping-pong: target becomes current
      previousTexture = currentTexture;
      currentTexture = targetTexture;
    }

    // Return the final texture (either last effect output or input if no effects)
    return currentTexture;
  }

  private drawEffectPass(
    effect: EffectPass,
    inputTexture: WebGLTexture,
    outputTexture: WebGLTexture,
    size: RenderSize
  ): void {
    if (!this.context) return;

    const gl = this.context.gl;
    
    // Set up framebuffer
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.context.framebuffer);
    gl.framebufferTexture2D(
      gl.FRAMEBUFFER,
      gl.COLOR_ATTACHMENT0,
      gl.TEXTURE_2D,
      outputTexture,
      0
    );

    gl.viewport(0, 0, size.width, size.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    // Get or create effect program
    let effectProgram: WebGLProgram | null | undefined = this.effectPrograms?.get(effect.effectKind);
    if (!effectProgram) {
      const shader = EFFECT_SHADERS[effect.effectKind];
      if (!shader) return;
      
      effectProgram = this.createProgram(VERTEX_SHADER, shader);
      if (effectProgram && this.effectPrograms) {
        this.effectPrograms.set(effect.effectKind, effectProgram);
      }
    }
    
    if (!effectProgram) return;

    gl.useProgram(effectProgram);

    // Bind input texture
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, inputTexture);
    gl.uniform1i(gl.getUniformLocation(effectProgram, "uTexture"), 0);

    // Set effect params
    const params = effect.params;
    for (const [key, value] of Object.entries(params)) {
      const loc = gl.getUniformLocation(effectProgram, `u${key.charAt(0).toUpperCase()}${key.slice(1)}`);
      if (loc) {
        if (typeof value === "number") {
          gl.uniform1f(loc, value);
        }
      }
    }

    // Draw
    gl.bindVertexArray(this.context.vao);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  private createRenderTarget(size: RenderSize): WebGLTexture | null {
    if (!this.context) return null;

    const gl = this.context.gl;
    const texture = gl.createTexture();
    webglTracker.trackCreate("textures", "backend");

    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA8,
      size.width,
      size.height,
      0,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      null
    );

    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    const fb = gl.createFramebuffer();
    webglTracker.trackCreate("framebuffers", "backend");
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);

    this.context.framebuffer = fb;

    return texture;
  }

  readPixels(size: RenderSize): ImageData | null {
    if (!this.context) return null;

    const gl = this.context.gl;
    const pixels = new Uint8Array(size.width * size.height * 4);

    gl.readPixels(0, 0, size.width, size.height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    return new ImageData(new Uint8ClampedArray(pixels), size.width, size.height);
  }

  getCapabilities(): BackendCapabilities | null {
    return this.capabilities;
  }

  getGL(): WebGL2RenderingContext | null {
    return this.context?.gl ?? null;
  }

  destroy(): void {
    if (!this.context) return;

    const gl = this.context.gl;

    for (const texture of Array.from(this.context.textures.values())) {
      gl.deleteTexture(texture);
      webglTracker.trackDelete("textures", "backend");
    }

    for (const buffer of Array.from(this.context.buffers.values())) {
      gl.deleteBuffer(buffer);
      webglTracker.trackDelete("buffers", "backend");
    }

    if (this.currentProgram) {
      gl.deleteProgram(this.currentProgram);
      webglTracker.trackDelete("programs", "backend");
    }

    this.context = null;
    this.currentProgram = null;
  }
}

export function createWebGLBackend(): WebGLBackend {
  return new WebGLBackend();
}