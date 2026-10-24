/**
 * Mega-shader fallback GLSL sources for GpuVideoWrapper.
 * Reference implementation for pipeline parity.
 */

export const VERTEX_SHADER = `
precision highp float;
attribute vec2 a_position;
attribute vec2 a_texCoord;
uniform float u_flipY;
varying vec2 v_texCoord;
// The quad's OWN coordinate, never flipped. Effects that need a stable
// position-in-the-output must use this: v_texCoord is the INPUT TEXTURE's
// coordinate, so it flips meaning between the source pass and an FBO pass
// (that is what u_flipY compensates). Anything reading a pass-independent
// position — the ASC CDL mask maths is the live case — would otherwise move
// depending on how many effects sit earlier in the chain.
varying vec2 v_quadCoord;

void main() {
  gl_Position = vec4(a_position, 0.0, 1.0);
  v_quadCoord = a_texCoord;
  // ── WHY THE FLIP IS A UNIFORM AND NOT A CONSTANT ──────────────────────────
  // The flip compensates the SOURCE texture's orientation, not the quad's, so
  // it is correct only while sampling that source.
  //
  // The DOM video is uploaded with UNPACK_FLIP_Y_WEBGL left at its default
  // (false), so the video's TOP row lands at v=0 — the opposite of the GL
  // convention this quad assumes, and the flip is what corrects it.
  //
  // A ping-pong FBO needs no correction: it is written through this same
  // vertex shader, so its rows are already stored pre-flipped, and sampling it
  // with v=a_texCoord.y reproduces the source's orientation exactly.
  //
  // Baking the flip into the shader therefore applied it ONCE PER PASS, and
  // orientation alternated with the effect count — one effect looked right,
  // adding a second turned the clip upside down, a third turned it back. The
  // flip must happen exactly once, when sampling the DOM source.
  float y = u_flipY > 0.5 ? 1.0 - a_texCoord.y : a_texCoord.y;
  v_texCoord = vec2(a_texCoord.x, y);
}
`;

// ============================================
// FRAGMENT SHADER - Lumetri Color Grading (Simplified)
// ============================================
export const FRAGMENT_SHADER = `
precision highp float;
varying vec2 v_texCoord;
// Stable, unflipped output position (see VERTEX_SHADER). Use this — not
// v_texCoord — for anything that must not move with the effect count.
varying vec2 v_quadCoord;
uniform sampler2D u_texture;

uniform float u_effectCount;

// ── Multi-pass effect chain ──────────────────────────────────────────────────
// The fragment shader is now one LINK in a chain: the render loop runs this
// program once per effect instance, feeding each result into the next. So the
// shader must be able to answer "which arm do I run for THIS pass?" instead of
// reading a shared per-kind slot.
//
// u_passKind is a small integer naming the effect kind this pass renders
// (see PASS_KIND_* below, and PASS_KIND_NAMES in the JS). It replaces the old
// model where every effect kind wrote its own scalar uniform and only the LAST
// same-kind instance survived. Because each pass binds its OWN uniform values,
// two same-kind instances no longer overwrite one another.
//
// u_passKind values:
//   0  = lumetri-color        8  = color-balance
//   1  = asc-cdl              9  = tint
//   2  = brightness          10  = extract
//   3  = contrast            11  = sharpen
//   4  = saturation          12  = camera-blur
//   5  = gaussian-blur       13  = directional-blur
//   6  = reduce-interlace-flicker
//   7  = unsharp-mask        14  = lighting-effects
//  -1  = identity (frame-global grading only, no per-instance arm)
uniform float u_passKind;

// True only when this pass should run a per-effect arm. When the frame has no
// per-instance effects we still run one pass, but purely for global grading.
uniform float u_hasPassKind;
// Input LUT (0=none, 1=arri-logc, 2=arri-logc2, 3=sony-slog, 4=sony-slog2, 5=canon-clog, 6=canon-clog3, 7=red-log, 8=red-log3g10, 9=panasonic-vlog, 10=fuji-flog, 11=dji-dlog)
uniform float u_inputLut;

// Global Color Grading
uniform float u_globalEnabled;
uniform float u_globalTemperature;
uniform float u_globalTint;
uniform float u_globalSaturation;
uniform float u_globalExposure;
uniform float u_globalContrast;
uniform float u_globalHighlights;
uniform float u_globalShadows;
uniform float u_globalWhites;
uniform float u_globalBlacks;
uniform float u_globalShadowsR;
uniform float u_globalShadowsG;
uniform float u_globalShadowsB;
uniform float u_globalMidtonesR;
uniform float u_globalMidtonesG;
uniform float u_globalMidtonesB;
uniform float u_globalHighlightsR;
uniform float u_globalHighlightsG;
uniform float u_globalHighlightsB;
uniform float u_globalVigAmount;
uniform float u_globalVigMidpoint;
uniform float u_globalVigRoundness;
uniform float u_globalVigFeather;
uniform float u_globalVigInvert;

// Global Creative
uniform float u_globalCreativeSaturation; // 0-200, default 100
uniform float u_globalVibrance;           // -100 to 100
uniform float u_globalFadedFilm;          // 0-100
uniform float u_globalSharpen;            // 0-100
uniform float u_globalShadowTintR;
uniform float u_globalShadowTintG;
uniform float u_globalShadowTintB;
uniform float u_globalHighlightTintR;
uniform float u_globalHighlightTintG;
uniform float u_globalHighlightTintB;
uniform float u_globalTintBalance;        // -100 to 100

// Global RGB Curves (scalar strength)
uniform float u_globalRgbCurveMaster;
uniform float u_globalRgbCurveRed;
uniform float u_globalRgbCurveGreen;
uniform float u_globalRgbCurveBlue;

// Global HSL Secondary
uniform float u_globalHslH;               // 0-360
uniform float u_globalHslS;               // 0-100
uniform float u_globalHslL;               // 0-100
uniform float u_globalCorrectionR;
uniform float u_globalCorrectionG;
uniform float u_globalCorrectionB;
uniform float u_globalCorrectionTemp;
uniform float u_globalCorrectionTint;
uniform float u_globalCorrectionContrast;
uniform float u_globalCorrectionSat;

uniform float u_lumetriTemperature;
uniform float u_lumetriTint;
uniform float u_lumetriSaturation;
uniform float u_lumetriExposure;
uniform float u_lumetriContrast;
uniform float u_lumetriHighlights;
uniform float u_lumetriShadows;
uniform float u_lumetriWhites;
uniform float u_lumetriBlacks;

// Color wheels
uniform float u_shadowsR;
uniform float u_shadowsG;
uniform float u_shadowsB;
uniform float u_midtonesR;
uniform float u_midtonesG;
uniform float u_midtonesB;
uniform float u_highlightsR;
uniform float u_highlightsG;
uniform float u_highlightsB;

// Creative tint
uniform float u_shadowTintR;
uniform float u_shadowTintG;
uniform float u_shadowTintB;
uniform float u_highlightTintR;
uniform float u_highlightTintG;
uniform float u_highlightTintB;
uniform float u_tintBalance; // -100 to 100: negative = more shadow, positive = more highlight

// RGB Curves — TRUE per-channel piecewise-linear (matches native WGSL/CPU):
// counts (master, red, green, blue; 0 = off) + 16 vec4 point slots (each
// vec4 = 2 points x0,y0,x1,y1 normalized 0..1, 4 slots per channel).
uniform vec4 u_rgbCurveCounts;
uniform vec4 u_rgbCurvePts[16];

// Hue vs Saturation Curves - separate uniforms for each curve type (WebGL 1 compatible)
// Curve 0: hueVsSat - S_out = S_in × f(H)
uniform int u_hueVsSatCount;
uniform vec3 u_hueVsSatPoints[10];

// Curve 1: hueVsHue - H_out = H_in + offset
uniform int u_hueVsHueCount;
uniform vec3 u_hueVsHuePoints[10];

// Curve 2: hueVsLuma - L_out = L_in + offset
uniform int u_hueVsLumaCount;
uniform vec3 u_hueVsLumaPoints[10];

// Curve 3: lumaVsSat - S_out = S_in × f(L)
uniform int u_lumaVsSatCount;
uniform vec3 u_lumaVsSatPoints[10];

// Curve 4: satVsSat - S_out = S_in × f(S)
uniform int u_satVsSatCount;
uniform vec3 u_satVsSatPoints[10];

// FIX: Flag to indicate if Hue/Sat curves have actual non-neutral deviation
uniform int u_hueSatCurvesActive;

// FIX: Per-curve active flags - computed in JS for cleaner architecture
uniform int u_hueVsLumaActive;

// ============================================
// NEW: LUT-BASED CURVES (PCHIP + Chroma-vector)
// ============================================
uniform sampler2D u_lumaVsSatLUT;   // 512-sample LUT for luma vs saturation
uniform sampler2D u_satVsSatLUT;      // 512-sample LUT for sat vs saturation  
uniform sampler2D u_hueVsSatLUT;       // 512-sample LUT for hue vs saturation
uniform int u_useLUTCurves;         // 1 = use new LUT method, 0 = use legacy

// Chroma-vector curve application (GPU-friendly, no HSL conversion)
vec3 applyChromaCurve(vec3 rgb, sampler2D lut) {
  // Calculate luma using Rec.709
  float Y = dot(rgb, vec3(0.2126, 0.7152, 0.0722));
  
  // Sample LUT at luma position (Y maps to [0,1])
  float gain = texture2D(lut, vec2(Y, 0.5)).r;
  
  // Chroma scaling: RGB_out = Y + gain * (RGB - Y)
  vec3 chroma = rgb - vec3(Y);
  vec3 result = vec3(Y) + gain * chroma;
  
  // Clamp to valid range
  return clamp(result, 0.0, 1.0);
}

// Creative
uniform float u_vibrance;
uniform float u_sharpen;
uniform vec2 u_texelSize;
uniform float u_fadedFilm;
uniform float u_creativeSaturation;

// Color Balance (RGB) - three-way color balance with shadows/midtones/highlights
uniform float u_colorBalanceShadowR;
uniform float u_colorBalanceShadowG;
uniform float u_colorBalanceShadowB;
uniform float u_colorBalanceMidtoneR;
uniform float u_colorBalanceMidtoneG;
uniform float u_colorBalanceMidtoneB;
uniform float u_colorBalanceHighlightR;
uniform float u_colorBalanceHighlightG;
uniform float u_colorBalanceHighlightB;
uniform float u_colorBalancePreserveLuma;
uniform int u_colorBalanceViewMode; // 0=color, 1=monochrome, 2=highContrast
uniform float u_highContrastThreshold; // 0-100
uniform float u_highContrastSoftness; // 0-100

// Tint effect - luminance-driven two-color interpolation
uniform float u_tintEnabled;
uniform vec3  u_tintBlack;     // Map Black To color (0..1 per channel)
uniform vec3  u_tintWhite;     // Map White To color (0..1 per channel)
uniform float u_tintAmount;    // Amount To Tint (0..1)

// Sharpen effect - Laplacian kernel (same as Lumetri sharpen)
uniform float u_standaloneSharpenEnabled;
uniform float u_standaloneSharpenAmount; // 0..100

// Extract effect - luminance-threshold masking
uniform float u_extractEnabled;
uniform float u_extractBlack;    // Black Input Level (0..255)
uniform float u_extractWhite;    // White Input Level (0..255)
uniform float u_extractSoftness; // Softness (0..100)
uniform float u_extractInvert;   // 0.0 or 1.0

// Camera Blur effect
uniform float u_cameraBlurEnabled;
uniform float u_cameraBlurPercent; // 0..100

// Gaussian Blur effect
uniform float u_gaussianBlurEnabled;
uniform float u_gaussianBlurRadius; // 0..100
uniform float u_gaussianBlurDimensions; // 0=both, 1=horizontal, 2=vertical
uniform float u_gaussianBlurRepeatEdge; // 0=clamp, 1=repeat edge pixels

// Directional Blur effect
uniform float u_directionalBlurEnabled;
uniform float u_directionalBlurAngle;  // degrees
uniform float u_directionalBlurLength; // 0..100

// Reduce Interlace Flicker effect
uniform float u_reduceFlickerEnabled;
uniform float u_reduceFlickerSoftness; // 0..100

// Unsharp Mask effect
uniform float u_unsharpMaskEnabled;
uniform float u_unsharpMaskAmount;    // 0..500
uniform float u_unsharpMaskRadius;    // 0.1..500
uniform float u_unsharpMaskThreshold; // 0..255

// Lighting Effects effect — identical math to the native WGSL arm
uniform float u_lightingEnabled;
uniform float u_lightingIntensity; // 0..300 (100 = default)
uniform float u_lightingAmbient;   // 0..100 (30 = default)
uniform float u_lightingType;      // 0=spot, 1=directional, 2=omni
uniform float u_lightingColorR;    // 0..1
uniform float u_lightingColorG;
uniform float u_lightingColorB;

// Standalone Brightness / Contrast / Saturation.
//
// These three are the simplest instance-collapse case and the one that was
// user-visible: two "Brightness" effects on one clip. The JS side had always
// uploaded u_brightness, but the fragment shader NEVER DECLARED OR READ IT —
// so the standalone arms silently did nothing on the GPU path and only the CSS
// filter showed any effect. Declared and applied here, each on its own pass.
uniform float u_brightness;  // factor, 1.0 = identity
uniform float u_contrast;    // factor, 1.0 = identity
uniform float u_saturation;  // factor, 1.0 = identity

// HSL Secondary (per-clip Lumetri). These power the key/mask/refine
// block below. They were previously used without being declared, so
// the fragment shader effectively never executed this code path.
uniform float u_hslEnabled;
uniform float u_hslHueMin;             // 0-360
uniform float u_hslHueMax;             // 0-360 (wraparound when min > max)
uniform float u_hslSatMin;             // 0-100
uniform float u_hslSatMax;             // 0-100
uniform float u_hslLumMin;             // 0-100
uniform float u_hslLumMax;             // 0-100
uniform float u_hslColorR;
uniform float u_hslColorG;
uniform float u_hslColorB;
uniform float u_hslSaturation;
uniform float u_hslContrast;
uniform float u_hslTemperature;       // -100..100 (warm/cool)
uniform float u_hslTint;              // -100..100 (green/magenta)
uniform float u_hslSharpen;           // 0..100
uniform float u_hslShowMask;
uniform float u_hslColorOrGray;        // 0 = color preview, 1 = gray preview, 2 = colored preview (tinted with the Set key color)
uniform vec3  u_hslKeyColor;          // RGB of the sampled Set / Add color, used by the Colored preview
uniform float u_hslInvert;
uniform float u_hslShowMaskOpacity;    // 0-1
uniform float u_hslDenoise;            // 0-100
uniform float u_hslBlur;               // 0-100
uniform float u_hslFeather;            // 0-100 (% of the key range width)

// Extract helper: smoothstep for luminance window masking
float extractSmoothstep(float edge0, float edge1, float x) {
  if (edge0 >= edge1) return step(edge0, x);
  float t = clamp((x - edge0) / (edge1 - edge0), 0.0, 1.0);
  return t * t * (3.0 - 2.0 * t);
}

vec3 applyExtractEffect(vec3 color) {
  // Step 1: Compute luminance (Rec.601)
  float L = dot(color, vec3(0.299, 0.587, 0.114));

  // Step 2: Show grayscale preview — user sees luminance map to identify bright/dark areas
  vec3 gray = vec3(L);

  // Step 3: Apply threshold masking on the grayscale
  float B = u_extractBlack / 255.0;
  float W = u_extractWhite / 255.0;
  float S = u_extractSoftness / 200.0;
  float alpha;
  if (S > 0.0001) {
    float lowMask = extractSmoothstep(B - S, B + S, L);
    float highMask = 1.0 - extractSmoothstep(W - S, W + S, L);
    alpha = lowMask * highMask;
  } else {
    alpha = step(B, L) * (1.0 - step(W, L));
  }
  if (u_extractInvert > 0.5) {
    alpha = 1.0 - alpha;
  }

  // Step 4: Final output = grayscale × alpha
  return gray * alpha;
}

// Camera Blur helper: radial disc blur from center.
// True-PSF kernel (identical to the native WGSL/CPU): the 13x13 tap lattice is
// spaced radius/6 texels apart so it tiles the disc CONTIGUOUSLY, and weights
// come from the ACTUAL texel distance (linear falloff to the rim). The old
// lattice spaced taps "radius" texels apart while weighting by tap index — at
// full export resolution that undersamples the image and produces a net/grid
// artifact.
vec3 applyCameraBlur(vec2 uv) {
  float radius = u_cameraBlurPercent * 0.1;
  if (radius < 0.001) return texture2D(u_texture, uv).rgb;
  float spacing = radius / 6.0;
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (int x = -6; x <= 6; x++) {
    for (int y = -6; y <= 6; y++) {
      vec2 off = vec2(float(x), float(y)) * spacing;
      float dist = length(off);
      if (dist > radius) continue;
      float weight = 1.0 - dist / max(radius, 0.001);
      color += texture2D(u_texture, uv + off * u_texelSize) * weight;
      total += weight;
    }
  }
  return (color / max(total, 0.001)).rgb;
}

// Gaussian Blur helper
// G(x,y) = (1 / 2πσ²) · e^(-(x² + y²)/(2σ²))
// Dimensions: 0=both, 1=horizontal only, 2=vertical only
// Repeat Edge Pixels: when enabled, clamp UVs to prevent dark borders
vec3 applyGaussianBlur(vec2 uv) {
  float radius = u_gaussianBlurRadius;
  if (radius < 0.001) return texture2D(u_texture, uv).rgb;
  // Map 0-100 slider to sigma (standard deviation)
  float sigma = max(0.5, radius * 0.15);
  // True-PSF kernel (identical to the native WGSL/CPU): weights come from the
  // tap's ACTUAL texel distance, spacing s = max(0.5, sigma/2) keeps >= 2 taps
  // per sigma (the old index-weighted lattice spaced taps sigma texels apart
  // -> moire/net at full export resolution), span ±3sigma = 99.7%.
  float spacing = max(0.5, sigma * 0.5);
  int taps = int(clamp(ceil(sigma * 3.0 / spacing), 1.0, 15.0));
  // Determine which axes to blur based on dimensions parameter
  bool horizontalOnly = u_gaussianBlurDimensions > 0.5 && u_gaussianBlurDimensions < 1.5;
  bool verticalOnly = u_gaussianBlurDimensions > 1.5;
  // Whether to repeat edge pixels (clamp to [0,1] to prevent dark borders)
  bool repeatEdge = u_gaussianBlurRepeatEdge > 0.5;
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (int x = -15; x <= 15; x++) {
    for (int y = -15; y <= 15; y++) {
      float fx = float(x);
      float fy = float(y);
      if (fx > float(taps) || -fx > float(taps) || fy > float(taps) || -fy > float(taps)) continue;
      // For horizontal only: skip vertical offsets (y != 0)
      if (horizontalOnly && y != 0) continue;
      // For vertical only: skip horizontal offsets (x != 0)
      if (verticalOnly && x != 0) continue;
      // Gaussian weight at the tap's true texel distance
      float d2 = (fx * fx + fy * fy) * spacing * spacing;
      float weight = exp(-d2 / (2.0 * sigma * sigma));
      // Sample at texel offsets scaled by the tap spacing
      vec2 offset = vec2(fx, fy) * u_texelSize * spacing;
      vec2 sampleUV = uv + offset;
      if (repeatEdge) {
        // Repeat Edge Pixels ON: clamp UV to [0,1] to extend edge pixels outward
        sampleUV = clamp(sampleUV, vec2(0.0), vec2(1.0));
      } else {
        // Repeat Edge Pixels OFF: skip samples outside bounds (they become black/transparent)
        // This creates dark edges when blurring near frame borders
        if (sampleUV.x < 0.0 || sampleUV.x > 1.0 || sampleUV.y < 0.0 || sampleUV.y > 1.0) continue;
      }
      color += texture2D(u_texture, sampleUV) * weight;
      total += weight;
    }
  }
  return (color / max(total, 0.001)).rgb;
}

// Directional Blur helper
// Blurs image along a direction without stretching
// B(x,y) = weighted average of pixels along direction θ
vec3 applyDirectionalBlur(vec2 uv) {
  float blurLen = u_directionalBlurLength;
  if (blurLen < 0.001) return texture2D(u_texture, uv).rgb;
  // Convert angle to radians and compute direction vector
  float angleRad = u_directionalBlurAngle * 3.14159265 / 180.0;
  vec2 dir = vec2(cos(angleRad), sin(angleRad));
  // Fixed number of samples for consistent quality
  int numSamples = 20;
  float totalWeight = 0.0;
  vec4 color = vec4(0.0);
  for (int i = -20; i <= 20; i++) {
    if (i < -numSamples || i > numSamples) continue;
    float fi = float(i);
    // Step size: spread samples evenly across blur length
    float stepPixels = blurLen / float(numSamples);
    // Current sample offset in pixels
    float sampleOffset = fi * stepPixels;
    // Convert pixel offset to UV space
    vec2 offset = dir * sampleOffset * u_texelSize;
    // Calculate sample position
    vec2 sampleUV = uv + offset;
    // SKIP samples outside image bounds - don't clamp to edge
    // This prevents stretching at edges
    if (sampleUV.x < 0.0 || sampleUV.x > 1.0 || sampleUV.y < 0.0 || sampleUV.y > 1.0) continue;
    // Gaussian-like weight: center pixel has highest weight
    float weight = 1.0 - abs(fi) / float(numSamples + 1);
    color += texture2D(u_texture, sampleUV) * weight;
    totalWeight += weight;
  }
  // If no valid samples (shouldn't happen unless blurLen is huge), return original
  if (totalWeight < 0.001) return texture2D(u_texture, uv).rgb;
  return (color / totalWeight).rgb;
}

// Reduce Interlace Flicker helper
vec3 applyReduceFlicker(vec2 uv) {
  float radius = u_reduceFlickerSoftness * 0.02;
  if (radius < 0.001) return texture2D(u_texture, uv).rgb;
  vec4 color = texture2D(u_texture, uv);
  vec4 above = texture2D(u_texture, uv + vec2(0.0, u_texelSize.y * radius));
  vec4 below = texture2D(u_texture, uv - vec2(0.0, u_texelSize.y * radius));
  return mix(color.rgb, (above.rgb + below.rgb) * 0.5, 0.5);
}

// Unsharp Mask helper
// Core equation: Output = Original + Amount × (Original − GaussianBlur(Original))
// if |Original - Blur| > Threshold: apply sharpening
vec3 applyUnsharpMask(vec2 uv) {
  vec4 original = texture2D(u_texture, uv);
  // Radius = Gaussian blur sigma for edge extraction (0.1-64 pixels)
  // Larger radius = broader edge detection
  float sigma = max(0.1, u_unsharpMaskRadius);
  // Kernel size: 3σ captures 99.7% of Gaussian distribution
  int kernelSize = int(clamp(ceil(sigma * 3.0), 1.0, 16.0));
  // Step 1: Create blurred version using Gaussian blur
  // Blurred = GaussianBlur(Original, Radius)
  vec4 blurred = vec4(0.0);
  float totalWeight = 0.0;
  for (int x = -16; x <= 16; x++) {
    for (int y = -16; y <= 16; y++) {
      if (float(x) > float(kernelSize) || float(-x) > float(kernelSize) || float(y) > float(kernelSize) || float(-y) > float(kernelSize)) continue;
      // Gaussian weight: G(x,y) = e^(-(x² + y²)/(2σ²))
      float dist2 = float(x * x + y * y);
      float weight = exp(-dist2 / (2.0 * sigma * sigma));
      vec2 offset = vec2(float(x), float(y)) * u_texelSize;
      blurred += texture2D(u_texture, uv + offset) * weight;
      totalWeight += weight;
    }
  }
  blurred /= max(totalWeight, 0.001);
  // Step 2: Edge Difference = Original - Blurred
  // Flat areas cancel out, only edges remain
  vec3 edgeMask = original.rgb - blurred.rgb;
  // Step 3: Threshold evaluation
  // if |Original - Blurred| > Threshold: sharpen, else: ignore
  // Threshold prevents sharpening noise and small differences
  float thresholdNorm = u_unsharpMaskThreshold / 255.0;
  vec3 absDiff = abs(edgeMask);
  float maxDiff = max(absDiff.r, max(absDiff.g, absDiff.b));
  // Hard threshold: sharpen only if difference exceeds threshold
  float thresholdMask = step(thresholdNorm, maxDiff);
  // Step 4: Apply sharpening
  // Output = Original + Amount × EdgeMask
  // Amount 0-500, divide by 100 to get 0-5x multiplier
  float amountScale = u_unsharpMaskAmount * 0.01;
  vec3 sharpened = original.rgb + edgeMask * amountScale * thresholdMask;
  return clamp(sharpened, 0.0, 1.0);
}

// Tint helper: apply luminance-driven two-color interpolation
// F = (1 - A) * P + A * [(1 - L) * Bm + L * Wm]
vec3 applyTintEffect(vec3 color) {
  // Rec.601 luminance (matches Premiere Pro)
  float L = dot(color, vec3(0.299, 0.587, 0.114));
  // Two-color interpolation based on luminance
  vec3 tinted = mix(u_tintBlack, u_tintWhite, L);
  // Blend with original using amount
  return mix(color, tinted, u_tintAmount);
}

// Vignette
uniform float u_vignetteEnabled;
uniform float u_vignetteAmount;
uniform float u_vignetteMidpoint;
uniform float u_vignetteRoundness;
uniform float u_vignetteFeather;
uniform float u_vignetteInvert;

// ASC CDL
uniform float u_asccdlEnabled;
uniform float u_asccdlSlopeR;
uniform float u_asccdlSlopeG;
uniform float u_asccdlSlopeB;
uniform float u_asccdlOffsetR;
uniform float u_asccdlOffsetG;
uniform float u_asccdlOffsetB;
uniform float u_asccdlPowerR;
uniform float u_asccdlPowerG;
uniform float u_asccdlPowerB;
uniform float u_asccdlSaturation;

// ASC CDL Mask Uniforms
uniform int u_asccdlMaskCount;
uniform float u_asccdlMaskEnabled[8];
uniform float u_asccdlMaskType[8]; // 0=rect, 1=oval, 2=polygon
uniform float u_asccdlMaskCenterX[8];
uniform float u_asccdlMaskCenterY[8];
uniform float u_asccdlMaskRadiusX[8];
uniform float u_asccdlMaskRadiusY[8];
uniform float u_asccdlMaskWidth[8];
uniform float u_asccdlMaskHeight[8];
uniform float u_asccdlMaskFeather[8];
uniform float u_asccdlMaskOpacity[8];
uniform float u_asccdlMaskExpansion[8];
uniform float u_asccdlMaskInverted[8];

float getLuma(vec3 c) {
  return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

float applyCurve(float value, float curveValue) {
  float deviation = curveValue * 0.004;
  return value + deviation * (value - 0.5) * 2.0;
}

// RGB to HSL conversion
vec3 rgb2hsl(vec3 c) {
  // Defensive clamp: out-of-range inputs cause extreme saturation values
  // (denominator approaches 0 when maxC+minC > 2.0 or < 0.0)
  c = clamp(c, 0.0, 1.0);
  float maxC = max(max(c.r, c.g), c.b);
  float minC = min(min(c.r, c.g), c.b);
  float l = (maxC + minC) / 2.0;
  float h = 0.0;
  float s = 0.0;
  
  if (maxC != minC) {
    float d = maxC - minC;
    float denominator = l > 0.5 ? (2.0 - maxC - minC) : (maxC + minC);
    s = d / max(denominator, 0.00001);
    
    if (maxC == c.r) {
      h = (c.g - c.b) / d + (c.g < c.b ? 6.0 : 0.0);
    } else if (maxC == c.g) {
      h = (c.b - c.r) / d + 2.0;
    } else {
      h = (c.r - c.g) / d + 4.0;
    }
    h /= 6.0;
  }
  
  return vec3(h, s, l);
}

// HSL to RGB conversion
float hue2rgb(float p, float q, float t) {
  if (t < 0.0) t += 1.0;
  if (t > 1.0) t -= 1.0;
  if (t < 1.0/6.0) return p + (q - p) * 6.0 * t;
  if (t < 1.0/2.0) return q;
  if (t < 2.0/3.0) return p + (q - p) * (2.0/3.0 - t) * 6.0;
  return p;
}

vec3 hsl2rgb(vec3 c) {
  if (c.y == 0.0) {
    return vec3(c.z);
  }
  
  float q = c.z < 0.5 ? c.z * (1.0 + c.y) : c.z + c.y - c.z * c.y;
  float p = 2.0 * c.z - q;
  
  return vec3(
    hue2rgb(p, q, c.x + 1.0/3.0),
    hue2rgb(p, q, c.x),
    hue2rgb(p, q, c.x - 1.0/3.0)
  );
}

// Linear interpolation
float lerp(float a, float b, float t) {
  return a + (b - a) * t;
}

// Interpolate for hue-based curves (circular piecewise)
// FIXED: Uses proper circular interpolation between adjacent points
// WebGL 1.0 compatible - fully unrolled
float interpolateHueCurveFixed(float inputX, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                            vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  if (count == 0) return 128.0;
  if (count == 1) return p0.y;
  
  // Check each adjacent pair - unrolled for WebGL 1.0
  // Pair 0-1
  if (count > 1) {
    // Handle wraparound case (points far apart on hue circle)
    if (p1.x < p0.x || abs(p1.x - p0.x) > 200.0) {
      // Wraparound: input is either at end (near 255) or beginning (near 0)
      if (inputX >= p0.x || inputX <= p1.x) {
        float t = (inputX >= p0.x) ? (inputX - p0.x) / (255.0 - p0.x + p1.x + 0.001) : (inputX + 255.0 - p0.x) / (255.0 - p0.x + p1.x + 0.001);
        return lerp(p0.y, p1.y, t);
      }
    } else {
      // Normal case - input between p0 and p1
      if (inputX >= p0.x && inputX <= p1.x) {
        return lerp(p0.y, p1.y, (inputX - p0.x) / (p1.x - p0.x + 0.001));
      }
    }
  }
  
  // Pair 1-2
  if (count > 2) {
    if (p2.x < p1.x || abs(p2.x - p1.x) > 200.0) {
      if (inputX >= p1.x || inputX <= p2.x) {
        float t = (inputX >= p1.x) ? (inputX - p1.x) / (255.0 - p1.x + p2.x + 0.001) : (inputX + 255.0 - p1.x) / (255.0 - p1.x + p2.x + 0.001);
        return lerp(p1.y, p2.y, t);
      }
    } else {
      if (inputX >= p1.x && inputX <= p2.x) {
        return lerp(p1.y, p2.y, (inputX - p1.x) / (p2.x - p1.x + 0.001));
      }
    }
  }
  
  // Pair 2-3
  if (count > 3) {
    if (p3.x < p2.x || abs(p3.x - p2.x) > 200.0) {
      if (inputX >= p2.x || inputX <= p3.x) {
        float t = (inputX >= p2.x) ? (inputX - p2.x) / (255.0 - p2.x + p3.x + 0.001) : (inputX + 255.0 - p2.x) / (255.0 - p2.x + p3.x + 0.001);
        return lerp(p2.y, p3.y, t);
      }
    } else {
      if (inputX >= p2.x && inputX <= p3.x) {
        return lerp(p2.y, p3.y, (inputX - p2.x) / (p3.x - p2.x + 0.001));
      }
    }
  }
  
  // Pair 3-4
  if (count > 4) {
    if (p4.x < p3.x || abs(p4.x - p3.x) > 200.0) {
      if (inputX >= p3.x || inputX <= p4.x) {
        float t = (inputX >= p3.x) ? (inputX - p3.x) / (255.0 - p3.x + p4.x + 0.001) : (inputX + 255.0 - p3.x) / (255.0 - p3.x + p4.x + 0.001);
        return lerp(p3.y, p4.y, t);
      }
    } else {
      if (inputX >= p3.x && inputX <= p4.x) {
        return lerp(p3.y, p4.y, (inputX - p3.x) / (p4.x - p3.x + 0.001));
      }
    }
  }
  
  // Pair 4-5
  if (count > 5) {
    if (p5.x < p4.x || abs(p5.x - p4.x) > 200.0) {
      if (inputX >= p4.x || inputX <= p5.x) {
        float t = (inputX >= p4.x) ? (inputX - p4.x) / (255.0 - p4.x + p5.x + 0.001) : (inputX + 255.0 - p4.x) / (255.0 - p4.x + p5.x + 0.001);
        return lerp(p4.y, p5.y, t);
      }
    } else {
      if (inputX >= p4.x && inputX <= p5.x) {
        return lerp(p4.y, p5.y, (inputX - p4.x) / (p5.x - p4.x + 0.001));
      }
    }
  }
  
  // Pair 5-6
  if (count > 6) {
    if (p6.x < p5.x || abs(p6.x - p5.x) > 200.0) {
      if (inputX >= p5.x || inputX <= p6.x) {
        float t = (inputX >= p5.x) ? (inputX - p5.x) / (255.0 - p5.x + p6.x + 0.001) : (inputX + 255.0 - p5.x) / (255.0 - p5.x + p6.x + 0.001);
        return lerp(p5.y, p6.y, t);
      }
    } else {
      if (inputX >= p5.x && inputX <= p6.x) {
        return lerp(p5.y, p6.y, (inputX - p5.x) / (p6.x - p5.x + 0.001));
      }
    }
  }
  
  // Pair 6-7
  if (count > 7) {
    if (p7.x < p6.x || abs(p7.x - p6.x) > 200.0) {
      if (inputX >= p6.x || inputX <= p7.x) {
        float t = (inputX >= p6.x) ? (inputX - p6.x) / (255.0 - p6.x + p7.x + 0.001) : (inputX + 255.0 - p6.x) / (255.0 - p6.x + p7.x + 0.001);
        return lerp(p6.y, p7.y, t);
      }
    } else {
      if (inputX >= p6.x && inputX <= p7.x) {
        return lerp(p6.y, p7.y, (inputX - p6.x) / (p7.x - p6.x + 0.001));
      }
    }
  }
  
  // Pair 7-8
  if (count > 8) {
    if (p8.x < p7.x || abs(p8.x - p7.x) > 200.0) {
      if (inputX >= p7.x || inputX <= p8.x) {
        float t = (inputX >= p7.x) ? (inputX - p7.x) / (255.0 - p7.x + p8.x + 0.001) : (inputX + 255.0 - p7.x) / (255.0 - p7.x + p8.x + 0.001);
        return lerp(p7.y, p8.y, t);
      }
    } else {
      if (inputX >= p7.x && inputX <= p8.x) {
        return lerp(p7.y, p8.y, (inputX - p7.x) / (p8.x - p7.x + 0.001));
      }
    }
  }
  
  // Pair 8-9
  if (count > 9) {
    if (p9.x < p8.x || abs(p9.x - p8.x) > 200.0) {
      if (inputX >= p8.x || inputX <= p9.x) {
        float t = (inputX >= p8.x) ? (inputX - p8.x) / (255.0 - p8.x + p9.x + 0.001) : (inputX + 255.0 - p8.x) / (255.0 - p8.x + p9.x + 0.001);
        return lerp(p8.y, p9.y, t);
      }
    } else {
      if (inputX >= p8.x && inputX <= p9.x) {
        return lerp(p8.y, p9.y, (inputX - p8.x) / (p9.x - p8.x + 0.001));
      }
    }
  }
  
// Edge cases - handle wraparound (red at both 0 and 255)
  // If near beginning (0-10) also check last points
  if (inputX < 10.0) {
    if (count > 0) {
      float t = (inputX + 10.0) / 10.0;
      return mix(p9.y, p0.y, t);
    }
  }
  // If near end (245-255) also check first points  
  if (inputX > 245.0 && count > 0) {
    float t = (inputX - 245.0) / 10.0;
    return mix(p9.y, p0.y, t);
  }
  // Edge cases - return neutral (128) when input is outside point range
  if (inputX < p0.x) return 128.0;
  if (inputX > p9.x) return 128.0;
  return clamp(p9.y, 0.0, 255.0);
}

// Legacy wrapper - uses new fixed interpolation
float interpolateHueCurve(float inputX, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                        vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  return interpolateHueCurveFixed(inputX, p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, count);
}

// Interpolate for non-circular curves (luma/sat based) - WebGL 1 compatible
float interpolateLinearCurve(float inputX, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                             vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  if (count == 0) return 128.0;
  // FIX: Single point should interpolate from (0,128) -> point -> (255,128), not return constant
  if (count == 1) {
    if (inputX < p0.x) {
      return mix(128.0, p0.y, inputX / (p0.x + 0.001));
    } else {
      return mix(p0.y, 128.0, (inputX - p0.x) / (255.0 - p0.x + 0.001));
    }
  }
  
// Check each interval with division-by-zero protection
  if (count > 1 && inputX >= p0.x && inputX <= p1.x) {
    float denom = max(abs(p1.x - p0.x), 0.001);
    float t = (inputX - p0.x) / denom;
    return mix(p0.y, p1.y, clamp(t, 0.0, 1.0));
  }
  if (count > 2 && inputX >= p1.x && inputX <= p2.x) {
    float denom = max(abs(p2.x - p1.x), 0.001);
    float t = (inputX - p1.x) / denom;
    return mix(p1.y, p2.y, clamp(t, 0.0, 1.0));
  }
  if (count > 3 && inputX >= p2.x && inputX <= p3.x) {
    float denom = max(abs(p3.x - p2.x), 0.001);
    float t = (inputX - p2.x) / denom;
    return mix(p2.y, p3.y, clamp(t, 0.0, 1.0));
  }
  if (count > 4 && inputX >= p3.x && inputX <= p4.x) {
    float denom = max(abs(p4.x - p3.x), 0.001);
    float t = (inputX - p3.x) / denom;
    return mix(p3.y, p4.y, clamp(t, 0.0, 1.0));
  }
  if (count > 5 && inputX >= p4.x && inputX <= p5.x) {
    float denom = max(abs(p5.x - p4.x), 0.001);
    float t = (inputX - p4.x) / denom;
    return mix(p4.y, p5.y, clamp(t, 0.0, 1.0));
  }
  if (count > 6 && inputX >= p5.x && inputX <= p6.x) {
    float denom = max(abs(p6.x - p5.x), 0.001);
    float t = (inputX - p5.x) / denom;
    return mix(p5.y, p6.y, clamp(t, 0.0, 1.0));
  }
  if (count > 7 && inputX >= p6.x && inputX <= p7.x) {
    float denom = max(abs(p7.x - p6.x), 0.001);
    float t = (inputX - p6.x) / denom;
    return mix(p6.y, p7.y, clamp(t, 0.0, 1.0));
  }
  if (count > 8 && inputX >= p7.x && inputX <= p8.x) {
    float denom = max(abs(p8.x - p7.x), 0.001);
    float t = (inputX - p7.x) / denom;
    return mix(p7.y, p8.y, clamp(t, 0.0, 1.0));
  }
  if (count > 9 && inputX >= p8.x && inputX <= p9.x) {
    float denom = max(abs(p9.x - p8.x), 0.001);
    float t = (inputX - p8.x) / denom;
    return mix(p8.y, p9.y, clamp(t, 0.0, 1.0));
  }
  
  // Edge cases - return neutral (128) when input is outside point range
  // This prevents darkening/brightening artifacts for pixels outside defined hue range
  if (inputX < p0.x) return 128.0;
  if (inputX > p9.x) return 128.0;
  return clamp(p9.y, 0.0, 255.0);
}

// FIX: Compute Gaussian hue weight for hue-selective curve application
// Uses circular distance to handle hue wraparound (0=360)
// WebGL 1.0 compatible - unrolled loop
float computeGaussianHueWeight(float pixelHue, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                             vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  if (count == 0) return 0.0;
  
  float maxWeight = 0.0;
  float sigma = 25.0;
  float twoSigmaSq = 2.0 * sigma * sigma;
  
  // Point 0
  if (count > 0) {
    float d = abs(pixelHue - p0.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 1
  if (count > 1) {
    float d = abs(pixelHue - p1.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 2
  if (count > 2) {
    float d = abs(pixelHue - p2.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 3
  if (count > 3) {
    float d = abs(pixelHue - p3.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 4
  if (count > 4) {
    float d = abs(pixelHue - p4.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 5
  if (count > 5) {
    float d = abs(pixelHue - p5.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 6
  if (count > 6) {
    float d = abs(pixelHue - p6.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 7
  if (count > 7) {
    float d = abs(pixelHue - p7.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 8
  if (count > 8) {
    float d = abs(pixelHue - p8.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 9
  if (count > 9) {
    float d = abs(pixelHue - p9.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  
  return maxWeight;
}

// TRUE per-channel RGB curve: anchored at black (0,0) and white (1,1),
// straight segments through points. A point on the diagonal keeps the
// curve diagonal — you bend it by dragging. WebGL1 compliant.
float applyPwlCurve(vec4 c0, vec4 c1, vec4 c2, vec4 c3, float count, float x) {
  if (count < 0.5) return x;
  float px[8]; float py[8];
  px[0]=c0.x; py[0]=c0.y; px[1]=c0.z; py[1]=c0.w;
  px[2]=c1.x; py[2]=c1.y; px[3]=c1.z; py[3]=c1.w;
  px[4]=c2.x; py[4]=c2.y; px[5]=c2.z; py[5]=c2.w;
  px[6]=c3.x; py[6]=c3.y; px[7]=c3.z; py[7]=c3.w;
  int n = int(count);
  // Segment [0,0] -> first point
  if (x <= px[0]) {
    float dx = px[0];
    if (dx < 0.000001) return py[0];
    return mix(0.0, py[0], clamp(x / dx, 0.0, 1.0));
  }
  // Segment last point -> [1,1] (unrolled, WebGL1 requires const index)
  if (n == 1 && x >= px[0]) { float dx = 1.0 - px[0]; if (dx < 0.000001) return py[0]; return mix(py[0], 1.0, clamp((x - px[0]) / dx, 0.0, 1.0)); }
  if (n == 2 && x >= px[1]) { float dx = 1.0 - px[1]; if (dx < 0.000001) return py[1]; return mix(py[1], 1.0, clamp((x - px[1]) / dx, 0.0, 1.0)); }
  if (n == 3 && x >= px[2]) { float dx = 1.0 - px[2]; if (dx < 0.000001) return py[2]; return mix(py[2], 1.0, clamp((x - px[2]) / dx, 0.0, 1.0)); }
  if (n == 4 && x >= px[3]) { float dx = 1.0 - px[3]; if (dx < 0.000001) return py[3]; return mix(py[3], 1.0, clamp((x - px[3]) / dx, 0.0, 1.0)); }
  if (n == 5 && x >= px[4]) { float dx = 1.0 - px[4]; if (dx < 0.000001) return py[4]; return mix(py[4], 1.0, clamp((x - px[4]) / dx, 0.0, 1.0)); }
  if (n == 6 && x >= px[5]) { float dx = 1.0 - px[5]; if (dx < 0.000001) return py[5]; return mix(py[5], 1.0, clamp((x - px[5]) / dx, 0.0, 1.0)); }
  if (n == 7 && x >= px[6]) { float dx = 1.0 - px[6]; if (dx < 0.000001) return py[6]; return mix(py[6], 1.0, clamp((x - px[6]) / dx, 0.0, 1.0)); }
  if (n == 8 && x >= px[7]) { float dx = 1.0 - px[7]; if (dx < 0.000001) return py[7]; return mix(py[7], 1.0, clamp((x - px[7]) / dx, 0.0, 1.0)); }
  // Segments between points
  for (int i = 0; i < 7; i++) {
    if (i >= n - 1) break;
    if (x >= px[i] && x <= px[i+1]) {
      float dx = px[i+1] - px[i];
      float t = dx > 0.000001 ? (x - px[i]) / dx : 0.0;
      return mix(py[i], py[i+1], clamp(t, 0.0, 1.0));
    }
  }
  return clamp(x, 0.0, 1.0);
}

// Apply all Hue/Saturation curves
vec3 applyHueSatCurves(vec3 color) {
  // Early exit: no curves active — skip unnecessary HSL roundtrip
  if (u_hueVsSatCount == 0 && u_hueVsHueCount == 0 &&
      u_hueVsLumaCount == 0 && u_lumaVsSatCount == 0 &&
      u_satVsSatCount == 0) {
    return color;
  }

  vec3 hsl = rgb2hsl(color);
  float hue = hsl.x * 255.0;
  float satIn = hsl.y;
  float luma = hsl.z;
  float hueOut = hsl.x;

  // Skip hue processing for near-black pixels (hue undefined in dark regions)
  if (luma < 0.01) {
    return color;
  }
  
// 0: hueVsSat - S_out = S_in × f(H)
  if (u_hueVsSatCount > 0) {
    float fH = interpolateHueCurve(hue, 
      u_hueVsSatPoints[0], u_hueVsSatPoints[1], u_hueVsSatPoints[2], u_hueVsSatPoints[3], u_hueVsSatPoints[4],
      u_hueVsSatPoints[5], u_hueVsSatPoints[6], u_hueVsSatPoints[7], u_hueVsSatPoints[8], u_hueVsSatPoints[9],
      u_hueVsSatCount);
    // INCREASED: Changed from /128 to /64 for 3x max
    float multiplier = clamp(
      1.0 + ((fH - 128.0) / 64.0),
      0.0,
      3.0
    );
    
    // REDUCE RED INTENSITY: Red is around hue 0-30 or 245-255
    bool isRed = (hue < 30.0) || (hue > 225.0);
    if (isRed) {
      multiplier = mix(1.0, multiplier, 0.3); // Reduce red to 30% of other colors
    }
    
    satIn = clamp(satIn * multiplier, 0.0, 1.0);
  }
  
  // 1: hueVsHue - H_out = H_in + offset
  if (u_hueVsHueCount > 0) {
    float offset = interpolateHueCurve(hue,
      u_hueVsHuePoints[0], u_hueVsHuePoints[1], u_hueVsHuePoints[2], u_hueVsHuePoints[3], u_hueVsHuePoints[4],
      u_hueVsHuePoints[5], u_hueVsHuePoints[6], u_hueVsHuePoints[7], u_hueVsHuePoints[8], u_hueVsHuePoints[9],
      u_hueVsHueCount);
    // INCREASED: Changed from 0.4 to 0.6 for stronger hue shifting
    float hueShift = (offset - 128.0) / 255.0 * 0.6;
    
    // REDUCE RED INTENSITY
    bool isRed = (hue < 30.0) || (hue > 225.0);
    if (isRed) {
      hueShift = hueShift * 0.3; // Reduce red to 30%
    }
    
    hueOut = mod(hueOut + hueShift + 1.0, 1.0);
  }
  
  // 2: hueVsLuma - L_out = L_in + offset
  // FIX: Use linear interpolation (not circular) for luma offsets
  // FIX: Only process if curve has actual non-neutral deviation
  // FIX: Apply hue-selective weighting - only affect pixels near selected hue range
  if (u_hueVsLumaCount > 0 && u_hueVsLumaActive > 0) {
    // FIX: 'hue' is already in 0-255 space (from line 662: hsl.x * 255.0)
    // DO NOT multiply by 255 again - that causes double-scaling and collapses weights to ~0
    float offset = interpolateLinearCurve(hue,
      u_hueVsLumaPoints[0], u_hueVsLumaPoints[1], u_hueVsLumaPoints[2], u_hueVsLumaPoints[3], u_hueVsLumaPoints[4],
      u_hueVsLumaPoints[5], u_hueVsLumaPoints[6], u_hueVsLumaPoints[7], u_hueVsLumaPoints[8], u_hueVsLumaPoints[9],
      u_hueVsLumaCount);
    // Clamp interpolation output to valid range
    offset = clamp(offset, 0.0, 255.0);
    float lumaShift = (offset - 128.0) / 255.0 * 1.0;
    
    // FIX: Compute hue-based influence weight (Gaussian with circular distance)
    // FIX: Use 'hue' directly - already in 0-255 space, not double-scaled
    float hueWeight = computeGaussianHueWeight(hue, 
      u_hueVsLumaPoints[0], u_hueVsLumaPoints[1], u_hueVsLumaPoints[2], u_hueVsLumaPoints[3], u_hueVsLumaPoints[4],
      u_hueVsLumaPoints[5], u_hueVsLumaPoints[6], u_hueVsLumaPoints[7], u_hueVsLumaPoints[8], u_hueVsLumaPoints[9],
      u_hueVsLumaCount);
    
    // Apply weighted offset - only affects pixels near selected hue range
    luma = clamp(luma + lumaShift * hueWeight, 0.0, 1.0);
  }
  
// 3: lumaVsSat - S_out = S_in × f(L)
  if (u_lumaVsSatCount > 0) {
    float fL = interpolateLinearCurve(luma * 255.0,
      u_lumaVsSatPoints[0], u_lumaVsSatPoints[1], u_lumaVsSatPoints[2], u_lumaVsSatPoints[3], u_lumaVsSatPoints[4],
      u_lumaVsSatPoints[5], u_lumaVsSatPoints[6], u_lumaVsSatPoints[7], u_lumaVsSatPoints[8], u_lumaVsSatPoints[9],
      u_lumaVsSatCount);
    // Gentler: ±50% max (y=0 → 50%, y=128 → 100%, y=255 → 150%)
    float multiplier = clamp(
      0.5 + (fL / 255.0) * 1.0,
      0.25,
      1.5
    );
    satIn = clamp(satIn * multiplier, 0.0, 1.0);
  }

  // 4: satVsSat - S_out = S_in × f(S)
  if (u_satVsSatCount > 0) {
    float fS = interpolateLinearCurve(satIn * 255.0,
      u_satVsSatPoints[0], u_satVsSatPoints[1], u_satVsSatPoints[2], u_satVsSatPoints[3], u_satVsSatPoints[4],
      u_satVsSatPoints[5], u_satVsSatPoints[6], u_satVsSatPoints[7], u_satVsSatPoints[8], u_satVsSatPoints[9],
      u_satVsSatCount);
    // Gentler: ±50% max
    float multiplier = clamp(
      0.5 + (fS / 255.0) * 1.0,
      0.25,
      1.5
    );
    satIn = clamp(satIn * multiplier, 0.0, 1.0);
  }
  
  return clamp(hsl2rgb(vec3(hueOut, satIn, luma)), 0.0, 1.0);
}

// Legacy function for compatibility
vec3 applyHueSatCurve(vec3 color) {
  return applyHueSatCurves(color);
}

// ============================================================
// INPUT LUT TRANSFORMS
// Convert LOG footage to Rec.709 display gamma
// ============================================================

// ARRI LogC to Linear
vec3 arriLogcToLinear(vec3 logc) {
  // ARRI LogC3 curve (EI 800)
  float cut = 0.011250;
  float a = 5.555556;
  float b = 0.052272;
  float c = 0.247190;
  float d = 0.385537;
  float e_val = 5.367655;
  float f = 0.092809;
  vec3 linear;
  linear.r = logc.r < cut ? (logc.r - d) / c : (pow(10.0, (logc.r - d) / c) - b) / a;
  linear.g = logc.g < cut ? (logc.g - d) / c : (pow(10.0, (logc.g - d) / c) - b) / a;
  linear.b = logc.b < cut ? (logc.b - d) / c : (pow(10.0, (logc.b - d) / c) - b) / a;
  return max(linear, 0.0);
}

// Linear to Rec.709 Gamma
vec3 linearToRec709(vec3 linear) {
  // Rec.709 transfer function
  vec3 rec709;
  rec709.r = linear.r <= 0.018 ? 4.500 * linear.r : 1.099 * pow(linear.r, 0.45) - 0.099;
  rec709.g = linear.g <= 0.018 ? 4.500 * linear.g : 1.099 * pow(linear.g, 0.45) - 0.099;
  rec709.b = linear.b <= 0.018 ? 4.500 * linear.b : 1.099 * pow(linear.b, 0.45) - 0.099;
  return clamp(rec709, 0.0, 1.0);
}

// ARRI LogC (full pipeline)
vec3 applyArriLogc(vec3 color) {
  vec3 linear = arriLogcToLinear(color);
  return linearToRec709(linear);
}

// ARRI LogC2 Rec.709 (direct conversion with matrix)
vec3 applyArriLogc2(vec3 color) {
  vec3 linear = arriLogcToLinear(color);
  // ARRI Wide Gamut to Rec.709 matrix (approximate)
  vec3 rec709;
  rec709.r = linear.r * 0.6770 + linear.g * 0.2280 + linear.b * 0.0950;
  rec709.g = linear.r * 0.0430 + linear.g * 0.9840 + linear.b * -0.0270;
  rec709.b = linear.r * -0.0110 + linear.g * 0.0640 + linear.b * 0.9470;
  return linearToRec709(max(rec709, 0.0));
}

// Sony S-Log to Linear
vec3 slogToLinear(vec3 slog) {
  // S-Log2 curve
  float a = 0.432699;
  float b = 0.037584;
  float c = 0.616596;
  float d = 0.030001;
  float e_val = 0.167756;
  vec3 linear;
  linear.r = slog.r < c ? (slog.r - d) / a : pow(10.0, (slog.r - e_val) / b);
  linear.g = slog.g < c ? (slog.g - d) / a : pow(10.0, (slog.g - e_val) / b);
  linear.b = slog.b < c ? (slog.b - d) / a : pow(10.0, (slog.b - e_val) / b);
  return max(linear, 0.0);
}

// Sony S-Log to Linear (S-Log2 variant)
vec3 slog2ToLinear(vec3 slog) {
  // S-Log2 optimized for highlights
  float a = 0.432699;
  float b = 0.037584;
  float c = 0.616596;
  float d = 0.030001;
  float e_val = 0.167756;
  vec3 linear;
  linear.r = slog.r < c ? (slog.r - d) / a : pow(10.0, (slog.r - e_val) / b) * 1.0;
  linear.g = slog.g < c ? (slog.g - d) / a : pow(10.0, (slog.g - e_val) / b) * 1.0;
  linear.b = slog.b < c ? (slog.b - d) / a : pow(10.0, (slog.b - e_val) / b) * 1.0;
  return max(linear, 0.0);
}

// Sony S-Log pipeline
vec3 applySonySlog(vec3 color) {
  return linearToRec709(slogToLinear(color));
}

vec3 applySonySlog2(vec3 color) {
  return linearToRec709(slog2ToLinear(color));
}

// Canon C-Log to Linear
vec3 clogToLinear(vec3 clog) {
  // Canon C-Log curve
  float cut = 0.0398;
  float a = 0.4531;
  float b = 0.0731;
  float c = 0.3333;
  vec3 linear;
  linear.r = clog.r < cut ? (clog.r - 0.0731) / 0.4531 : (pow(10.0, (clog.r - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.g = clog.g < cut ? (clog.g - 0.0731) / 0.4531 : (pow(10.0, (clog.g - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.b = clog.b < cut ? (clog.b - 0.0731) / 0.4531 : (pow(10.0, (clog.b - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  return max(linear, 0.0);
}

// Canon C-Log3 to Linear
vec3 clog3ToLinear(vec3 clog) {
  // C-Log3 with expanded highlight range
  float cut = 0.014;
  float a = 0.4531;
  float b = 0.0731;
  vec3 linear;
  linear.r = clog.r < cut ? (clog.r - 0.0731) / 0.4531 : (pow(10.0, (clog.r - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.g = clog.g < cut ? (clog.g - 0.0731) / 0.4531 : (pow(10.0, (clog.g - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.b = clog.b < cut ? (clog.b - 0.0731) / 0.4531 : (pow(10.0, (clog.b - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  // C-Log3 has better highlight handling
  linear = linear * 1.1;
  return max(linear, 0.0);
}

// Canon C-Log pipeline
vec3 applyCanonClog(vec3 color) {
  return linearToRec709(clogToLinear(color));
}

vec3 applyCanonClog3(vec3 color) {
  return linearToRec709(clog3ToLinear(color));
}

// RED Log to Linear
vec3 redLogToLinear(vec3 redlog) {
  // REDLogFilm curve
  float a = 0.0;
  float b = 1.0;
  float c = 0.0;
  float d = 1.0;
  vec3 linear;
  linear.r = pow(10.0, (redlog.r - 0.0) / 0.6) - 0.0;
  linear.g = pow(10.0, (redlog.g - 0.0) / 0.6) - 0.0;
  linear.b = pow(10.0, (redlog.b - 0.0) / 0.6) - 0.0;
  return max(linear, 0.0);
}

// RED Log3G10 to Linear
vec3 redLog3g10ToLinear(vec3 redlog) {
  // RED Log3G10 - 10 stops of dynamic range
  float a = 0.0;
  float b = 1.0;
  float c = 0.0;
  float d = 1.0;
  vec3 linear;
  linear.r = pow(10.0, (redlog.r - 0.0) / 0.6) - 0.0;
  linear.g = pow(10.0, (redlog.g - 0.0) / 0.6) - 0.0;
  linear.b = pow(10.0, (redlog.b - 0.0) / 0.6) - 0.0;
  // Log3G10 has better shadow handling
  linear = linear * 0.9;
  return max(linear, 0.0);
}

// RED pipelines
vec3 applyRedLog(vec3 color) {
  return linearToRec709(redLogToLinear(color));
}

vec3 applyRedLog3g10(vec3 color) {
  return linearToRec709(redLog3g10ToLinear(color));
}

// Panasonic V-Log to Linear
vec3 vlogToLinear(vec3 vlog) {
  // V-Log curve (similar to Cineon)
  float cut = 0.01;
  float a = 0.241514;
  float b = 0.088621;
  float c = 0.528242;
  float d = 0.078462;
  float e_val = 0.161290;
  vec3 linear;
  linear.r = vlog.r < cut ? (vlog.r - d) / a : pow(10.0, (vlog.r - e_val) / b);
  linear.g = vlog.g < cut ? (vlog.g - d) / a : pow(10.0, (vlog.g - e_val) / b);
  linear.b = vlog.b < cut ? (vlog.b - d) / a : pow(10.0, (vlog.b - e_val) / b);
  return max(linear, 0.0);
}

// Panasonic V-Log pipeline
vec3 applyPanasonicVlog(vec3 color) {
  // V-Log often has a slight green tint, compensate
  vec3 linear = vlogToLinear(color);
  linear.g = linear.g * 0.98; // Slight green reduction
  return linearToRec709(linear);
}

// Fuji F-Log to Linear
vec3 flogToLinear(vec3 flog) {
  // F-Log curve (filmic response)
  float cut = 0.01;
  float a = 0.313280;
  float b = 0.078462;
  float c = 0.528242;
  float d = 0.078462;
  float e_val = 0.161290;
  vec3 linear;
  linear.r = flog.r < cut ? (flog.r - d) / a : pow(10.0, (flog.r - e_val) / b);
  linear.g = flog.g < cut ? (flog.g - d) / a : pow(10.0, (flog.g - e_val) / b);
  linear.b = flog.b < cut ? (flog.b - d) / a : pow(10.0, (flog.b - e_val) / b);
  return max(linear, 0.0);
}

// Fuji F-Log pipeline
vec3 applyFujiFlog(vec3 color) {
  // F-Log has rich greens/blues, preserve them
  vec3 linear = flogToLinear(color);
  return linearToRec709(linear);
}

// DJI D-Log to Linear
vec3 dlogToLinear(vec3 dlog) {
  // D-Log curve (drone footage)
  float cut = 0.01;
  float a = 0.241514;
  float b = 0.088621;
  float c = 0.528242;
  float d = 0.078462;
  float e_val = 0.161290;
  vec3 linear;
  linear.r = dlog.r < cut ? (dlog.r - d) / a : pow(10.0, (dlog.r - e_val) / b);
  linear.g = dlog.g < cut ? (dlog.g - d) / a : pow(10.0, (dlog.g - e_val) / b);
  linear.b = dlog.b < cut ? (dlog.b - d) / a : pow(10.0, (dlog.b - e_val) / b);
  return max(linear, 0.0);
}

// DJI D-Log pipeline
vec3 applyDjiDlog(vec3 color) {
  // D-Log often needs contrast boost
  vec3 linear = dlogToLinear(color);
  return linearToRec709(linear);
}

// Master LUT apply function
vec3 applyInputLut(vec3 color, float lutId) {
  if (lutId < 0.5) return color; // None
  if (lutId < 1.5) return applyArriLogc(color); // ARRI LogC
  if (lutId < 2.5) return applyArriLogc2(color); // ARRI LogC2 Rec.709
  if (lutId < 3.5) return applySonySlog(color); // Sony S-Log
  if (lutId < 4.5) return applySonySlog2(color); // Sony S-Log2
  if (lutId < 5.5) return applyCanonClog(color); // Canon C-Log
  if (lutId < 6.5) return applyCanonClog3(color); // Canon C-Log3
  if (lutId < 7.5) return applyRedLog(color); // RED Log
  if (lutId < 8.5) return applyRedLog3g10(color); // RED Log3G10
  if (lutId < 9.5) return applyPanasonicVlog(color); // Panasonic V-Log
  if (lutId < 10.5) return applyFujiFlog(color); // Fuji F-Log
  if (lutId < 11.5) return applyDjiDlog(color); // DJI D-Log
  return color;
}

// ===== HSL mask helpers (FRAGMENT SHADER global scope) =====
// These MUST live in the fragment shader so the Refine pass
// (denoise + blur) can re-evaluate the mask at neighbour UVs.
// They mirror the inline mask computation below so the cleaned
// mask has the same shape as the raw mask.

// Re-evaluates the HSL key mask at an arbitrary uv.
float gHSLKeyMask(vec2 uv) {
  vec3 c = texture2D(u_texture, uv).rgb;
  float cmax = max(max(c.r, c.g), c.b);
  float cmin = min(min(c.r, c.g), c.b);
  float dlt = cmax - cmin;
  float pH = 0.0;
  if (dlt > 0.001) {
    if (cmax == c.r) pH = mod((c.g - c.b) / dlt, 6.0);
    else if (cmax == c.g) pH = (c.b - c.r) / dlt + 2.0;
    else pH = (c.r - c.g) / dlt + 4.0;
    pH /= 6.0;
    if (pH < 0.0) pH += 1.0;
  }
  float pL = (cmax + cmin) * 0.5;
  float pS = dlt > 0.001 ? dlt / (1.0 - abs(2.0 * pL - 1.0)) : 0.0;
  float pY = dot(c, vec3(0.2126, 0.7152, 0.0722));
  // Boundary-feathered window for each axis. The mask is 1 INSIDE
  // [min, max] and ramps to 0 OUTSIDE, with the feather positioned
  // at the boundary. The old formula positioned the feathers INSIDE
  // the range, which made the mask drop to 0 at the exact range
  // bounds and gave an essentially zero mask for any narrow user-
  // picked range. Feather is proportional to the range width
  // (u_hslFeather percent of the width, minimum 0.005 of the full
  // range) so tight ranges still produce a usable mask and wide
  // ranges get a visible soft edge.
  float featherPct = u_hslFeather * 0.01;
  float hMn = u_hslHueMin / 360.0;
  float hMx = u_hslHueMax / 360.0;
  float hWidth = abs(hMx - hMn);
  if (hWidth > 0.999) hWidth = 1.0; // full range = no feather
  float hFeather = max(0.005, hWidth * featherPct);
  float hMask;
  if (hMx >= hMn) {
    hMask = smoothstep(hMn - hFeather, hMn, pH) *
            (1.0 - smoothstep(hMx, hMx + hFeather, pH));
  } else {
    // Wraparound: pixel is selected if pH <= hMx (below upper) OR
    // pH >= hMn (above lower). Each side gets its own feather.
    hMask = max(
      smoothstep(hMn - hFeather, hMn, pH),
      1.0 - smoothstep(hMx, hMx + hFeather, pH)
    );
  }
  float sMn = u_hslSatMin / 100.0;
  float sMx = u_hslSatMax / 100.0;
  float sWidth = abs(sMx - sMn);
  if (sWidth > 0.999) sWidth = 1.0;
  float sFeather = max(0.005, sWidth * featherPct);
  float sMask = smoothstep(sMn - sFeather, sMn, pS) *
                (1.0 - smoothstep(sMx, sMx + sFeather, pS));
  float lMn = u_hslLumMin / 100.0;
  float lMx = u_hslLumMax / 100.0;
  float lWidth = abs(lMx - lMn);
  if (lWidth > 0.999) lWidth = 1.0;
  float lFeather = max(0.005, lWidth * featherPct);
  float lMask = smoothstep(lMn - lFeather, lMn, pY) *
                (1.0 - smoothstep(lMx, lMx + lFeather, pY));
  return hMask * sMask * lMask;
}

// Box-blur the key mask at uv. radius is the half-width in pixels.
// Returns the unblurred mask when radius < 0.5. The maximum radius
// is 25 px; values above that are clamped so we can unroll a fixed
// inner loop (GLSL ES 1.0 requires a constant loop bound).
float gHSLCleanedMask(vec2 uv, float radius) {
  if (radius < 0.5) return gHSLKeyMask(uv);
  float r = min(floor(radius), 25.0);
  vec2 px = u_texelSize;
  float sum = 0.0;
  float count = 0.0;
  for (int dy = -25; dy <= 25; dy++) {
    if (float(dy) < -r || float(dy) > r) continue;
    for (int dx = -25; dx <= 25; dx++) {
      if (float(dx) < -r || float(dx) > r) continue;
      sum += gHSLKeyMask(uv + vec2(float(dx), float(dy)) * px);
      count += 1.0;
    }
  }
  return count > 0.0 ? sum / count : gHSLKeyMask(uv);
}

void main() {
  vec2 safeUV = clamp(v_texCoord, 0.001, 0.999);
  vec4 texColor = texture2D(u_texture, safeUV);
  vec3 color = texColor.rgb;
  
if (u_effectCount <= 0.0 && u_globalEnabled <= 0.5) {
    gl_FragColor = texColor;
    return;
  }
  
  // Only process other effects if any is non-zero
  bool needsGrading = (
    // Global grading enabled
    u_globalEnabled > 0.5 ||
    // Input LUT (a lumetri arm — gated on the pass kind below, but listed
    // here so the whole-pass early-out still fires)
    u_inputLut > 0.5 ||
    // Trigger grading whenever ASC CDL is enabled (identity transform at defaults = no visual change, but correct pipeline activation)
    u_asccdlEnabled > 0.5 ||
    u_lumetriTemperature != 0.0 || u_lumetriTint != 0.0 ||
    u_lumetriExposure != 0.0 || u_lumetriContrast != 0.0 || u_lumetriHighlights != 0.0 ||
    u_lumetriShadows != 0.0 || u_lumetriWhites != 0.0 || u_lumetriBlacks != 0.0 ||
    u_shadowsR != 0.0 || u_shadowsG != 0.0 || u_shadowsB != 0.0 ||
    u_midtonesR != 0.0 || u_midtonesG != 0.0 || u_midtonesB != 0.0 ||
    u_highlightsR != 0.0 || u_highlightsG != 0.0 || u_highlightsB != 0.0 ||
    u_shadowTintR != 0.0 || u_shadowTintG != 0.0 || u_shadowTintB != 0.0 ||
    u_highlightTintR != 0.0 || u_highlightTintG != 0.0 || u_highlightTintB != 0.0 ||
    u_vibrance != 0.0 || u_sharpen != 0.0 || u_fadedFilm != 0.0 || u_creativeSaturation != 100.0 ||
    u_vignetteEnabled > 0.5 || u_lumetriSaturation != 100.0 ||
    u_rgbCurveCounts.x > 0.5 || u_rgbCurveCounts.y > 0.5 || u_rgbCurveCounts.z > 0.5 || u_rgbCurveCounts.w > 0.5 ||
    u_hueSatCurvesActive > 0 ||
    // Color Balance (RGB) - three-way color balance
    u_colorBalanceShadowR != 0.0 || u_colorBalanceShadowG != 0.0 || u_colorBalanceShadowB != 0.0 ||
    u_colorBalanceMidtoneR != 0.0 || u_colorBalanceMidtoneG != 0.0 || u_colorBalanceMidtoneB != 0.0 ||
    u_colorBalanceHighlightR != 0.0 || u_colorBalanceHighlightG != 0.0 || u_colorBalanceHighlightB != 0.0 ||
    u_colorBalanceViewMode != 0 ||
    u_highContrastThreshold != 50.0 || u_highContrastSoftness != 20.0 ||
    // Tint effect
    u_tintEnabled > 0.5 ||
    // HSL Secondary (per-clip Lumetri)
    u_hslEnabled > 0.5 ||
    // Global HSL Secondary correction
    u_globalCorrectionR != 0.0 || u_globalCorrectionG != 0.0 || u_globalCorrectionB != 0.0 ||
    u_globalCorrectionTemp != 0.0 || u_globalCorrectionTint != 0.0 ||
    u_globalCorrectionContrast != 0.0 || u_globalCorrectionSat != 0.0 ||
    // Extract effect
    u_extractEnabled > 0.5 ||
    // Standalone Sharpen effect
    u_standaloneSharpenEnabled > 0.5 ||
    // Blur effects
    u_cameraBlurEnabled > 0.5 ||
    u_gaussianBlurEnabled > 0.5 ||
    u_directionalBlurEnabled > 0.5 ||
    u_reduceFlickerEnabled > 0.5 ||
    u_unsharpMaskEnabled > 0.5 ||
    // Lighting Effects
    u_brightness != 1.0 || u_contrast != 1.0 || u_saturation != 1.0 ||
    u_lightingEnabled > 0.5
  );
  
  // Early return when no effects need grading - preserves original image at defaults
  if (!needsGrading) {
    gl_FragColor = texColor;
    return;
  }

  // ── Per-pass arm selection ──────────────────────────────────────────────
  // u_passKind names the ONE effect instance this pass is responsible for.
  // Anything that is not this pass's kind must stay inert, otherwise a chain of
  // N passes would re-apply the same effect N times.
  bool kLumetri    = u_passKind < 0.5;
  bool kAscCdl     = u_passKind > 0.5 && u_passKind < 1.5;
  bool kBrightness = u_passKind > 1.5 && u_passKind < 2.5;
  bool kContrast   = u_passKind > 2.5 && u_passKind < 3.5;
  bool kSaturation = u_passKind > 3.5 && u_passKind < 4.5;
  bool kGaussian   = u_passKind > 4.5 && u_passKind < 5.5;
  bool kReduceFlk  = u_passKind > 5.5 && u_passKind < 6.5;
  bool kUnsharp    = u_passKind > 6.5 && u_passKind < 7.5;
  bool kColorBal   = u_passKind > 7.5 && u_passKind < 8.5;
  bool kTint       = u_passKind > 8.5 && u_passKind < 9.5;
  bool kExtract    = u_passKind > 9.5 && u_passKind < 10.5;
  bool kSharpen    = u_passKind > 10.5 && u_passKind < 11.5;
  bool kCamBlur    = u_passKind > 11.5 && u_passKind < 12.5;
  bool kDirBlur    = u_passKind > 12.5 && u_passKind < 13.5;
  bool kLighting   = u_passKind > 13.5 && u_passKind < 14.5;
  // A pass with no per-instance arm (identity / global-grading-only) runs none
  // of the per-effect blocks but still applies global grading.
  bool kNone       = u_hasPassKind < 0.5;

  // ===== INPUT LUT (applied first - converts LOG to Rec.709) =====
  #ifdef EFFECT_LUMETRI
  if (u_inputLut > 0.5) {
    color = applyInputLut(color, u_inputLut);
  }
#endif

  // ===== BLUR EFFECTS (applied FIRST to original texture) =====
  // Blur must come before color grading so grading is applied to blurred result

  // Camera Blur
  #ifdef EFFECT_CAMBLUR
    color = applyCameraBlur(v_texCoord);
  #endif

  // Gaussian Blur
  #ifdef EFFECT_GAUSSIAN
    color = applyGaussianBlur(v_texCoord);
  #endif

  // Directional Blur
  #ifdef EFFECT_DIRBLUR
    color = applyDirectionalBlur(v_texCoord);
  #endif

  // Reduce Interlace Flicker
  #ifdef EFFECT_REDUCEFLK
    color = applyReduceFlicker(v_texCoord);
  #endif

  // ===== LIGHTING EFFECTS =====
  // Identical math to the native WGSL lighting-effects arm: spatial falloff
  // per light type, gain tinted by the light color, ambient floor 0.05.
  #ifdef EFFECT_LIGHTING
    float intensity = u_lightingIntensity / 100.0;
    float ambient = u_lightingAmbient / 100.0;
    vec3 lightRgb = vec3(u_lightingColorR, u_lightingColorG, u_lightingColorB);
    float d = length(v_texCoord - vec2(0.5)) * 1.41421356;
    float falloff = 1.0;
    if (u_lightingType < 0.5) {
      // Spot: full light inside r=0.25, fading to 0 at r=0.85.
      falloff = 1.0 - smoothstep(0.25, 0.85, d);
    } else if (u_lightingType > 1.5) {
      // Omni: soft radial glow.
      falloff = exp(-d * d * 4.0);
    }
    vec3 gain = vec3(ambient) + intensity * 0.7 * falloff * lightRgb;
    gain = max(gain, vec3(0.05));
    color = clamp(color * gain, 0.0, 1.0);
  #endif

  // ===== COLOR GRADING EFFECTS (applied to blurred result) =====
  // This entire block is the lumetri-color arm: it must only run on the pass
  // whose u_passKind names lumetri. Otherwise a chain of N passes would apply
  // the same Lumetri grade N times.
  float lum = getLuma(color);
  #ifdef EFFECT_LUMETRI

  // White balance
  if (u_lumetriTemperature != 0.0) {
    color.r = color.r + u_lumetriTemperature * 0.0008;
    color.b = color.b - u_lumetriTemperature * 0.001;
    color = clamp(color, 0.0, 1.0);
  }
  
  if (u_lumetriTint != 0.0) {
    // Green-Magenta axis (opponent color space)
    // Positive tint → green shift: boost G, reduce R and B
    // Negative tint → magenta shift: reduce G, boost R and B
    float tintShift = u_lumetriTint * 0.0004;
    color.r -= tintShift;
    color.g += tintShift * 2.0;
    color.b -= tintShift;
    // Clamp immediately — green can overflow above 1.0 on white/near-white
    // pixels, causing precision artifacts in downstream operations
    color = clamp(color, 0.0, 1.0);
  }
  
  // Basic corrections
  if (u_lumetriExposure != 0.0) {
    color = color * (1.0 + u_lumetriExposure * 0.05);
  }
  
  if (u_lumetriContrast != 0.0) {
    color = (color - 0.5) * (1.0 + u_lumetriContrast * 0.04) + 0.5;
  }
  
  // Saturation: 0=grayscale, 100=normal, 200=2x saturated
  float satFactor = u_lumetriSaturation / 100.0;
  color = mix(vec3(lum), color, satFactor);
  
  // RGB Curves - TRUE per-channel piecewise-linear (locked decision):
  // master maps every channel, then R/G/B map their own channel.
  if (u_rgbCurveCounts.x > 0.5) {
    color.r = applyPwlCurve(u_rgbCurvePts[0], u_rgbCurvePts[1], u_rgbCurvePts[2], u_rgbCurvePts[3], u_rgbCurveCounts.x, color.r);
    color.g = applyPwlCurve(u_rgbCurvePts[0], u_rgbCurvePts[1], u_rgbCurvePts[2], u_rgbCurvePts[3], u_rgbCurveCounts.x, color.g);
    color.b = applyPwlCurve(u_rgbCurvePts[0], u_rgbCurvePts[1], u_rgbCurvePts[2], u_rgbCurvePts[3], u_rgbCurveCounts.x, color.b);
  }
  if (u_rgbCurveCounts.y > 0.5) {
    color.r = applyPwlCurve(u_rgbCurvePts[4], u_rgbCurvePts[5], u_rgbCurvePts[6], u_rgbCurvePts[7], u_rgbCurveCounts.y, color.r);
  }
  if (u_rgbCurveCounts.z > 0.5) {
    color.g = applyPwlCurve(u_rgbCurvePts[8], u_rgbCurvePts[9], u_rgbCurvePts[10], u_rgbCurvePts[11], u_rgbCurveCounts.z, color.g);
  }
  if (u_rgbCurveCounts.w > 0.5) {
    color.b = applyPwlCurve(u_rgbCurvePts[12], u_rgbCurvePts[13], u_rgbCurvePts[14], u_rgbCurvePts[15], u_rgbCurveCounts.w, color.b);
  }
  
  // Hue vs Saturation Curves (all 5 types)
  color = applyHueSatCurves(color);
   
  // Sharpen - apply BEFORE tints
  if (u_sharpen > 0.0) {
    vec3 left = texture2D(u_texture, v_texCoord - vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 right = texture2D(u_texture, v_texCoord + vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 top = texture2D(u_texture, v_texCoord - vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 bottom = texture2D(u_texture, v_texCoord + vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 laplacian = color - (left + right + top + bottom) * 0.25;
    float sharpenAmount = u_sharpen * 0.1;
    color = clamp(color + laplacian * sharpenAmount, 0.0, 1.0);
  }
  
  // Color wheels - Premiere-style physics with luma-preserving chroma bias
  if (u_shadowsR != 0.0 || u_shadowsG != 0.0 || u_shadowsB != 0.0 ||
      u_midtonesR != 0.0 || u_midtonesG != 0.0 || u_midtonesB != 0.0 ||
      u_highlightsR != 0.0 || u_highlightsG != 0.0 || u_highlightsB != 0.0) {
    
    // 1) Compute luma (Rec.709)
    float Y = dot(color, vec3(0.2126, 0.7152, 0.0722));
    
    // 2) Chroma decomposition: C = RGB - Y
    vec3 C = color - vec3(Y);
    
    // 3) Weight functions (Premiere-accurate): smooth, overlapping windows
    // Shadows: 0.0-0.45, fades 0.25-0.45
    float ws = 1.0 - smoothstep(0.25, 0.45, Y);
    // Highlights: 0.55-1.0, starts 0.55-0.75
    float wh = smoothstep(0.55, 0.75, Y);
    // Midtones: the remaining (overlap gap)
    float wm = 1.0 - ws - wh;
    wm = max(wm, 0.0);
    
    // 4) Normalize weights (critical for stability)
    float weightSum = ws + wm + wh + 1e-6;
    ws /= weightSum;
    wm /= weightSum;
    wh /= weightSum;
    
    // 5) Build bias vectors from wheel values
    vec3 biasS = vec3(u_shadowsR, u_shadowsG, u_shadowsB) * 0.01;
    vec3 biasM = vec3(u_midtonesR, u_midtonesG, u_midtonesB) * 0.01;
    vec3 biasH = vec3(u_highlightsR, u_highlightsG, u_highlightsB) * 0.01;
    
    // 6) Luma-preserving projection (energy conservation)
    float yS = dot(biasS, vec3(0.2126, 0.7152, 0.0722));
    float yM = dot(biasM, vec3(0.2126, 0.7152, 0.0722));
    float yH = dot(biasH, vec3(0.2126, 0.7152, 0.0722));
    biasS -= yS * vec3(1.0);
    biasM -= yM * vec3(1.0);
    biasH -= yH * vec3(1.0);
    
    // Clamp to prevent extreme values
    biasS = clamp(biasS, -0.5, 0.5);
    biasM = clamp(biasM, -0.5, 0.5);
    biasH = clamp(biasH, -0.5, 0.5);
    
    // 7) Apply weighted chroma bias
    vec3 C2 = C + ws * biasS + wm * biasM + wh * biasH;
    
    // 8) Recombine: RGB = Y + C'
    color = vec3(Y) + C2;
    
    // 9) Soft clip to prevent harsh clipping
    color = clamp(color, 0.0, 1.0);
  }
  
  // Tonal range
  // Blacks: only deepest shadows (0.0 - 0.2 luminance)
  float blackMask = 1.0 - smoothstep(0.0, 0.2, lum);
  if (u_lumetriBlacks != 0.0) {
    color = color + vec3(u_lumetriBlacks * 0.01) * blackMask;
  }
  
  // Shadows: dark areas (0.0 - 0.5 luminance) - multiply for proper effect
  float shadowMask = 1.0 - smoothstep(0.0, 0.5, lum);
  if (u_lumetriShadows != 0.0) {
    color = color * (1.0 + u_lumetriShadows * 0.03 * shadowMask);
  }
  
  // Highlights: bright areas (0.4 - 1.0 luminance)
  float highlightMask = smoothstep(0.4, 1.0, lum);
  if (u_lumetriHighlights != 0.0) {
    color = color * (1.0 + u_lumetriHighlights * 0.005 * highlightMask);
  }
  
  // Whites: brightest areas only (0.8 - 1.0 luminance)
  float whiteMask = smoothstep(0.8, 1.0, lum);
  if (u_lumetriWhites != 0.0) {
    color = color + vec3(u_lumetriWhites * 0.01) * whiteMask;
  }
  
  // ============================================
  // CREATIVE - FIXED
  // ============================================
  
  // 1. Saturation (Creative): 0=grayscale, 100=normal, 200=2x
  float csatInput = u_creativeSaturation;
  if (csatInput != 100.0) {
    float csat = clamp(csatInput / 100.0, 0.0, 2.0);
    color = mix(vec3(lum), color, csat);
  }
  
  // Shadow/Highlight tint with tintBalance
  // tintBalance: -100 = all shadow, +100 = all highlight, 0 = equal
  float shadowWeight = 1.0;
  float highlightWeight = 1.0;
  if (u_tintBalance != 0.0) {
    float balance = u_tintBalance / 100.0; // -1 to 1
    if (balance < 0.0) {
      shadowWeight = 1.0 + abs(balance);
      highlightWeight = 1.0 - abs(balance) * 0.5;
    } else {
      highlightWeight = 1.0 + abs(balance);
      shadowWeight = 1.0 - abs(balance) * 0.5;
    }
  }
  
  // FIXED: Include ALL three channels (R, G, B) in tint construction
  // Using proper opponent-space conversion like main color wheels
  if (u_shadowTintR != 0.0 || u_shadowTintG != 0.0 || u_shadowTintB != 0.0) {
    float shadowMask = (1.0 - lum) * 0.9 * shadowWeight;
    // Full 3-channel opponent-space tint: R→red axis, G→green axis, B→blue axis
    vec3 tintColor = vec3(
      -u_shadowTintR * 0.004 + u_shadowTintB * 0.002,  // Red + Blue contribution
      u_shadowTintR * 0.004 - u_shadowTintG * 0.004,     // Red - Green contribution
      u_shadowTintG * 0.004 - u_shadowTintB * 0.002      // Green - Blue contribution
    );
    color = color + tintColor * shadowMask;
  }
  
  if (u_highlightTintR != 0.0 || u_highlightTintG != 0.0 || u_highlightTintB != 0.0) {
    float highlightMask = lum * 0.9 * highlightWeight;
    // Full 3-channel opponent-space tint for highlights
    vec3 tintColor = vec3(
      -u_highlightTintR * 0.004 + u_highlightTintB * 0.002,
      u_highlightTintR * 0.004 - u_highlightTintG * 0.004,
      u_highlightTintG * 0.004 - u_highlightTintB * 0.002
    );
    color = color + tintColor * highlightMask;
  }
  
  // 2. Vibrance - FIXED: stronger selective saturation boost
  // Vibrance boosts muted colors more, saturated colors less
  if (u_vibrance != 0.0) {
    float pixelSat = abs(color.r - lum) + abs(color.g - lum) + abs(color.b - lum);
    float vibranceAmount = u_vibrance * 0.01;  // 10x stronger
    float selectiveBoost = vibranceAmount * (1.0 - clamp(pixelSat * 2.0, 0.0, 1.0));
    color = color + (color - vec3(lum)) * selectiveBoost;
  }
  
  // 3. Faded Film - FIXED: lift blacks + reduce contrast
  if (u_fadedFilm != 0.0) {
    float fade = u_fadedFilm * 0.001;
    color = color + fade * 0.08;
    color = (color - 0.5) * (1.0 - fade * 0.4) + 0.5;
  }
  
  #endif // end kLumetri

  // ASC CDL - Per-channel SOP + Saturation
  // Only apply when user has explicitly modified parameters (userModified flag)
  // The enabled uniform is now 0 by default, so we just check it directly
  vec3 gradedColor = color;
  
  #ifdef EFFECT_ASCCDL
  if (u_asccdlEnabled > 0.5) {
    gradedColor = color;
    
    // Calculate cumulative mask alpha from all ASC CDL masks (unrolled for WebGL 1 compatibility)
    float totalMaskAlpha = 0.0;
    float px = v_quadCoord.x;
    // Was 1.0 - v_texCoord.y. v_texCoord is the input TEXTURE's coordinate,
    // so on the source pass it is the flip of the quad's, and on an FBO pass it
    // is not — which made the mask move when another effect was inserted ahead
    // of this one. v_quadCoord is the quad's own coordinate, so this is the
    // same value the source pass always produced, on every pass.
    float py = v_quadCoord.y;
    
    // Mask 0
    if (u_asccdlMaskCount > 0 && u_asccdlMaskEnabled[0] > 0.5) {
      float cx0 = u_asccdlMaskCenterX[0] / 100.0;
      float cy0 = u_asccdlMaskCenterY[0] / 100.0;
      float rx0 = u_asccdlMaskRadiusX[0] / 100.0;
      float ry0 = u_asccdlMaskRadiusY[0] / 100.0;
      float mw0 = u_asccdlMaskWidth[0] / 100.0;
      float mh0 = u_asccdlMaskHeight[0] / 100.0;
      float feather0 = u_asccdlMaskFeather[0] / 100.0;
      float opacity0 = u_asccdlMaskOpacity[0] / 100.0;
      float expand0 = u_asccdlMaskExpansion[0] / 100.0;
      bool inv0 = u_asccdlMaskInverted[0] > 0.5;
      int mt0 = int(u_asccdlMaskType[0]);
      
      float ma0 = 0.0;
      if (mt0 == 1) {
        float erx0 = rx0 + expand0;
        float ery0 = ry0 + expand0;
        float dx0 = (px - cx0) / erx0;
        float dy0 = (py - cy0) / ery0;
        float d0 = sqrt(dx0 * dx0 + dy0 * dy0);
        ma0 = 1.0 - smoothstep(1.0 - feather0, 1.0, d0);
      } else {
        float left0 = cx0 - mw0 / 2.0 - expand0;
        float right0 = cx0 + mw0 / 2.0 + expand0;
        float top0 = cy0 - mh0 / 2.0 - expand0;
        float bottom0 = cy0 + mh0 / 2.0 + expand0;
        float dx0 = abs(px - cx0);
        float dy0 = abs(py - cy0);
        float maxD0 = max(abs(px - left0), abs(px - right0));
        maxD0 = max(maxD0, abs(py - top0));
        maxD0 = max(maxD0, abs(py - bottom0));
        float outerD0 = max(dx0, dy0);
        ma0 = 1.0 - smoothstep(outerD0 - feather0, outerD0, maxD0);
      }
      ma0 *= opacity0;
      if (inv0) ma0 = 1.0 - ma0;
      totalMaskAlpha = max(totalMaskAlpha, ma0);
    }
    
    // Mask 1
    if (u_asccdlMaskCount > 1 && u_asccdlMaskEnabled[1] > 0.5) {
      float cx1 = u_asccdlMaskCenterX[1] / 100.0;
      float cy1 = u_asccdlMaskCenterY[1] / 100.0;
      float rx1 = u_asccdlMaskRadiusX[1] / 100.0;
      float ry1 = u_asccdlMaskRadiusY[1] / 100.0;
      float mw1 = u_asccdlMaskWidth[1] / 100.0;
      float mh1 = u_asccdlMaskHeight[1] / 100.0;
      float feather1 = u_asccdlMaskFeather[1] / 100.0;
      float opacity1 = u_asccdlMaskOpacity[1] / 100.0;
      float expand1 = u_asccdlMaskExpansion[1] / 100.0;
      bool inv1 = u_asccdlMaskInverted[1] > 0.5;
      int mt1 = int(u_asccdlMaskType[1]);
      
      float ma1 = 0.0;
      if (mt1 == 1) {
        float erx1 = rx1 + expand1;
        float ery1 = ry1 + expand1;
        float dx1 = (px - cx1) / erx1;
        float dy1 = (py - cy1) / ery1;
        float d1 = sqrt(dx1 * dx1 + dy1 * dy1);
        ma1 = 1.0 - smoothstep(1.0 - feather1, 1.0, d1);
      } else {
        float maxD1 = max(abs(px - (cx1 - mw1 / 2.0 - expand1)), abs(px - (cx1 + mw1 / 2.0 + expand1)));
        maxD1 = max(maxD1, abs(py - (cy1 - mh1 / 2.0 - expand1)));
        maxD1 = max(maxD1, abs(py - (cy1 + mh1 / 2.0 + expand1)));
        float outerD1 = max(abs(px - cx1), abs(py - cy1));
        ma1 = 1.0 - smoothstep(outerD1 - feather1, outerD1, maxD1);
      }
      ma1 *= opacity1;
      if (inv1) ma1 = 1.0 - ma1;
      totalMaskAlpha = max(totalMaskAlpha, ma1);
    }
    
    vec3 c = color;
    
    // Get saturation with safe default (min 0.01 to prevent complete desaturation)
    float sat = max(u_asccdlSaturation, 0.01);
    
    // Step 1: Slope (multiplicative gain) - default to 1.0 if not set
    float slopeR = (u_asccdlSlopeR == 0.0) ? 1.0 : u_asccdlSlopeR;
    float slopeG = (u_asccdlSlopeG == 0.0) ? 1.0 : u_asccdlSlopeG;
    float slopeB = (u_asccdlSlopeB == 0.0) ? 1.0 : u_asccdlSlopeB;
    c.r = c.r * slopeR;
    c.g = c.g * slopeG;
    c.b = c.b * slopeB;
    
    // Step 2: Offset (additive lift)
    c.r = c.r + u_asccdlOffsetR;
    c.g = c.g + u_asccdlOffsetG;
    c.b = c.b + u_asccdlOffsetB;
    
    // Step 3: Power (gamma-style tonal shaping) - default to 1.0, clamp negatives before power
    float powerR = (u_asccdlPowerR == 0.0) ? 1.0 : u_asccdlPowerR;
    float powerG = (u_asccdlPowerG == 0.0) ? 1.0 : u_asccdlPowerG;
    float powerB = (u_asccdlPowerB == 0.0) ? 1.0 : u_asccdlPowerB;
    c = max(c, vec3(0.0));
    c.r = pow(c.r, powerR);
    c.g = pow(c.g, powerG);
    c.b = pow(c.b, powerB);
    
    // Step 4: Saturation - Rec.709 luma separation
    float luma = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    c = luma + sat * (c - luma);
    
    gradedColor = c;
    
    // Apply mask - blend original and graded based on mask alpha
    // If no masks (maskCount=0), apply grading to entire image
    if (u_asccdlMaskCount > 0) {
      color = mix(color, gradedColor, totalMaskAlpha);
    } else {
      color = gradedColor;
    }
  }
#endif

  // Color Balance (RGB) - three-way color balance with shadows/midtones/highlights
  #ifdef EFFECT_COLORBAL
  if ((u_colorBalanceShadowR != 0.0 || u_colorBalanceShadowG != 0.0 || u_colorBalanceShadowB != 0.0 ||
      u_colorBalanceMidtoneR != 0.0 || u_colorBalanceMidtoneG != 0.0 || u_colorBalanceMidtoneB != 0.0 ||
      u_colorBalanceHighlightR != 0.0 || u_colorBalanceHighlightG != 0.0 || u_colorBalanceHighlightB != 0.0)) {
    
    // Calculate luminance for tonal region determination (Rec.709)
    float luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
    
    // Professional tonal masks with proper overlapping transitions
    float shadowMask = 1.0 - smoothstep(0.18, 0.45, luma);
    float highlightMask = smoothstep(0.55, 0.82, luma);
    // Midtone as proper bell curve for true centered tonal region
    float midtoneMask = smoothstep(0.20, 0.45, luma) * (1.0 - smoothstep(0.55, 0.80, luma));
    
    // Normalize masks to prevent tonal energy imbalance
    float totalWeight = shadowMask + midtoneMask + highlightMask + 1e-6;
    shadowMask /= totalWeight;
    midtoneMask /= totalWeight;
    highlightMask /= totalWeight;
    
    // Apply RGB offsets to each tonal region
    vec3 shadowOffset = vec3(u_colorBalanceShadowR, u_colorBalanceShadowG, u_colorBalanceShadowB);
    vec3 midtoneOffset = vec3(u_colorBalanceMidtoneR, u_colorBalanceMidtoneG, u_colorBalanceMidtoneB);
    vec3 highlightOffset = vec3(u_colorBalanceHighlightR, u_colorBalanceHighlightG, u_colorBalanceHighlightB);
    
    // Apply offsets weighted by tonal masks
    color = color + shadowOffset * shadowMask + midtoneOffset * midtoneMask + highlightOffset * highlightMask;
    
    // Final clamp to ensure valid RGB range
    color = clamp(color, 0.0, 1.0);
  }
#endif

  // Visualization modes - applied AFTER all grading as final output transform
  if (u_colorBalanceViewMode == 1) {
    // Monochrome: convert to grayscale (Rec.709)
    float gray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    color.rgb = vec3(gray);
  } else if (u_colorBalanceViewMode == 2) {
    // High Contrast Preview: Extract-style with adjustable threshold and softness
    float gray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    gray = pow(gray, 0.75);
    // Threshold: 0-100 slider maps to 0.0-1.0
    float threshold = u_highContrastThreshold / 100.0;
    // Softness: 0-100 slider maps to 0.0-1.0 range
    float softness = u_highContrastSoftness / 100.0;
    // Calculate bounds with proper clamping to prevent smoothstep edge cases
    float lower = max(0.0, threshold - softness);
    float upper = min(1.0, threshold + softness);
    // Ensure minimum gap to prevent smoothstep(EQUAL, EQUAL, x) undefined behavior
    float gap = upper - lower;
    if (gap < 0.01) {
      float center = clamp(threshold, 0.01, 0.99);
      lower = center - 0.005;
      upper = center + 0.005;
    }
    gray = smoothstep(lower, upper, gray);
    color.rgb = vec3(gray);
  }

  // Standalone Brightness / Contrast / Saturation — one arm per pass, so two
  // same-kind instances each get their own full application instead of the
  // second overwriting the first's uniform.
  #ifdef EFFECT_BRIGHTNESS
    color = clamp(color * u_brightness, 0.0, 1.0);
  #endif
  #ifdef EFFECT_CONTRAST
    color = clamp((color - 0.5) * u_contrast + 0.5, 0.0, 1.0);
  #endif
  #ifdef EFFECT_SATURATION
    float satLum = getLuma(color);
    color = clamp(mix(vec3(satLum), color, u_saturation), 0.0, 1.0);
  #endif

  // Tint - luminance-driven two-color interpolation
  #ifdef EFFECT_TINT
    color = applyTintEffect(color);
  #endif

  // Extract - luminance-threshold masking
  #ifdef EFFECT_EXTRACT
    color = applyExtractEffect(color);
  #endif

  // Unsharp Mask - sharpening effect (applied after blur)
  #ifdef EFFECT_UNSHARP
    color = applyUnsharpMask(v_texCoord);
  #endif

  // Standalone Sharpen - Laplacian kernel (same math as Lumetri sharpen)
  #ifdef EFFECT_SHARPEN
    vec3 sLeft = texture2D(u_texture, v_texCoord - vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 sRight = texture2D(u_texture, v_texCoord + vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 sTop = texture2D(u_texture, v_texCoord - vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 sBottom = texture2D(u_texture, v_texCoord + vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 sLaplacian = color - (sLeft + sRight + sTop + sBottom) * 0.25;
    float sAmount = u_standaloneSharpenAmount * 0.1;
    color = clamp(color + sLaplacian * sAmount, 0.0, 1.0);
  #endif

  // Vignette - FIXED: proper roundness and feather support + invert
  // NOTE: Should migrate to shared grading/vignette.ts for canonical math
  if (u_vignetteEnabled > 0.5 && u_vignetteAmount != 0.0) {
    // Aspect-corrected distance from center
    vec2 centered = v_texCoord - vec2(0.5);
    // Apply roundness (simplified - would use aspect ratio for full correctness)
    float roundnessFactor = 1.0 + (u_vignetteRoundness / 100.0);
    vec2 adjusted = centered * vec2(1.0, roundnessFactor);
    float dist = length(adjusted) * 2.0; // Normalize to 0-1
    
    // Proper feather band: inner edge = midpoint, outer edge = midpoint + feather
    float innerEdge = u_vignetteMidpoint / 100.0;
    float featherNorm = u_vignetteFeather / 100.0;
    float outerEdge = min(1.0, innerEdge + featherNorm);
    
    // Vignette semantics (corrected — was inverted): effect strength is 0 at
    // the center and ramps to 1 at the outer edge, so positive Amount
    // darkens the frame edges (Premiere behavior) and negative Amount
    // lightens them.
    float vig = smoothstep(innerEdge, outerEdge, dist);
    
    // Invert: flip the vignette (center becomes edge, edge becomes center)
    if (u_vignetteInvert > 0.5) {
      vig = 1.0 - vig;
    }
    
    // Apply with proper direction (negative = lighten)
    float normalizedAmount = u_vignetteAmount / 100.0;
    if (normalizedAmount > 0.0) {
      color = color * (1.0 - vig * normalizedAmount);
    } else {
      color = color + (1.0 - color) * vig * abs(normalizedAmount);
    }
  }
  
  // ===== GLOBAL COLOR GRADING PASS =====
  if (u_globalEnabled > 0.5) {
    // White balance
    color.r += u_globalTemperature * 0.01;
    color.b -= u_globalTemperature * 0.01;
    color.g += u_globalTint * 0.005;
    color = clamp(color, 0.0, 1.0);

    // Exposure
    color.rgb *= pow(2.0, u_globalExposure);

    // Contrast
    color.rgb = (color.rgb - 0.5) * (1.0 + u_globalContrast) + 0.5;

    // Highlights/Shadows/Whites/Blacks
    float gLuma = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    color.rgb += u_globalHighlights * smoothstep(0.5, 1.0, gLuma);
    color.rgb += u_globalShadows * (1.0 - smoothstep(0.0, 0.5, gLuma));
    color.rgb += u_globalWhites * smoothstep(0.8, 1.0, gLuma);
    color.rgb -= u_globalBlacks * (1.0 - smoothstep(0.0, 0.2, gLuma));

    // Saturation
    float gGray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    color.rgb = mix(vec3(gGray), color.rgb, u_globalSaturation);

    // Color Wheels
    float gLumaCW = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    float gShadowW = 1.0 - smoothstep(0.25, 0.45, gLumaCW);
    float gHighlightW = smoothstep(0.55, 0.75, gLumaCW);
    float gMidtoneW = 1.0 - gShadowW - gHighlightW;
    vec3 gC = color.rgb - vec3(gLumaCW);
    gC += vec3(u_globalShadowsR, u_globalShadowsG, u_globalShadowsB) * gShadowW * 0.01;
    gC += vec3(u_globalMidtonesR, u_globalMidtonesG, u_globalMidtonesB) * gMidtoneW * 0.01;
    gC += vec3(u_globalHighlightsR, u_globalHighlightsG, u_globalHighlightsB) * gHighlightW * 0.01;
    color.rgb = vec3(gLumaCW) + gC;

    // ===== GLOBAL CREATIVE =====
    float gLumCreative = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));

    // Creative Saturation: 0=grayscale, 100=normal, 200=2x
    if (u_globalCreativeSaturation != 100.0) {
      float gCSat = clamp(u_globalCreativeSaturation / 100.0, 0.0, 2.0);
      color.rgb = mix(vec3(gLumCreative), color.rgb, gCSat);
    }

    // Shadow/Highlight Tint with balance
    float gShadowTW = 1.0;
    float gHighlightTW = 1.0;
    if (u_globalTintBalance != 0.0) {
      float gBal = u_globalTintBalance / 100.0;
      if (gBal < 0.0) {
        gShadowTW = 1.0 + abs(gBal);
        gHighlightTW = 1.0 - abs(gBal) * 0.5;
      } else {
        gHighlightTW = 1.0 + abs(gBal);
        gShadowTW = 1.0 - abs(gBal) * 0.5;
      }
    }

    if (u_globalShadowTintR != 0.0 || u_globalShadowTintG != 0.0 || u_globalShadowTintB != 0.0) {
      float gSTMask = (1.0 - gLumCreative) * 0.9 * gShadowTW;
      vec3 gSTintColor = vec3(
        -u_globalShadowTintR * 0.004 + u_globalShadowTintB * 0.002,
        u_globalShadowTintR * 0.004 - u_globalShadowTintG * 0.004,
        u_globalShadowTintG * 0.004 - u_globalShadowTintB * 0.002
      );
      color.rgb += gSTintColor * gSTMask;
    }

    if (u_globalHighlightTintR != 0.0 || u_globalHighlightTintG != 0.0 || u_globalHighlightTintB != 0.0) {
      float gHTMask = gLumCreative * 0.9 * gHighlightTW;
      vec3 gHTintColor = vec3(
        -u_globalHighlightTintR * 0.004 + u_globalHighlightTintB * 0.002,
        u_globalHighlightTintR * 0.004 - u_globalHighlightTintG * 0.004,
        u_globalHighlightTintG * 0.004 - u_globalHighlightTintB * 0.002
      );
      color.rgb += gHTintColor * gHTMask;
    }

    // Vibrance
    if (u_globalVibrance != 0.0) {
      float gPixelSat = abs(color.r - gLumCreative) + abs(color.g - gLumCreative) + abs(color.b - gLumCreative);
      float gVibAmount = u_globalVibrance * 0.01;
      float gSelBoost = gVibAmount * (1.0 - clamp(gPixelSat * 2.0, 0.0, 1.0));
      color.rgb += (color.rgb - vec3(gLumCreative)) * gSelBoost;
    }

    // Faded Film
    if (u_globalFadedFilm != 0.0) {
      float gFade = u_globalFadedFilm * 0.001;
      color.rgb += gFade * 0.08;
      color.rgb = (color.rgb - 0.5) * (1.0 - gFade * 0.4) + 0.5;
    }

    // Global Sharpen
    if (u_globalSharpen > 0.0) {
      vec3 gLeft = texture2D(u_texture, v_texCoord - vec2(u_texelSize.x * 2.0, 0.0)).rgb;
      vec3 gRight = texture2D(u_texture, v_texCoord + vec2(u_texelSize.x * 2.0, 0.0)).rgb;
      vec3 gTop = texture2D(u_texture, v_texCoord - vec2(0.0, u_texelSize.y * 2.0)).rgb;
      vec3 gBottom = texture2D(u_texture, v_texCoord + vec2(0.0, u_texelSize.y * 2.0)).rgb;
      vec3 gLap = color.rgb - (gLeft + gRight + gTop + gBottom) * 0.25;
      color.rgb = clamp(color.rgb + gLap * u_globalSharpen * 0.1, 0.0, 1.0);
    }

    // ===== GLOBAL RGB CURVES =====
    if (u_globalRgbCurveMaster != 0.0) {
      color.r = applyCurve(color.r, u_globalRgbCurveMaster);
      color.g = applyCurve(color.g, u_globalRgbCurveMaster);
      color.b = applyCurve(color.b, u_globalRgbCurveMaster);
    }
    if (u_globalRgbCurveRed != 0.0) {
      float gEff = u_globalRgbCurveRed * 0.01;
      color.r += gEff * (1.0 - color.r);
      color.g -= gEff * 0.3 * color.r;
      color.b -= gEff * 0.3 * color.r;
    }
    if (u_globalRgbCurveGreen != 0.0) {
      float gEff = u_globalRgbCurveGreen * 0.01;
      color.g += gEff * (1.0 - color.g);
      color.r -= gEff * 0.3 * color.g;
      color.b -= gEff * 0.3 * color.g;
    }
    if (u_globalRgbCurveBlue != 0.0) {
      float gEff = u_globalRgbCurveBlue * 0.01;
      color.b += gEff * (1.0 - color.b);
      color.r -= gEff * 0.3 * color.b;
      color.g -= gEff * 0.3 * color.b;
    }


    // ===== RANGE-BASED HSL SECONDARY (Lumetri per-clip) =====
    // Builds a per-pixel mask from the H/S/L key range, then blends
    // the correction in only where the mask is non-zero. Mirrors
    // the implementation in the standalone ColorGradingPipeline
    // shader so the per-clip u_hsl* uniforms actually do something.
    // u_hslEnabled gates the whole block; the legacy single-target
    // path below remains as a fallback for clips still using the
    // simplified grading surface.
    // The HSL block always runs while the effect is enabled. The old
    // "any non-default uniform" gating meant the block silently
    // skipped when the user just opened the panel with default
    // ranges, which made the mask preview and corrections look
    // broken. With full default ranges the mask is 1.0 everywhere
    // (corrections apply globally) and Show Mask renders a flat
    // color/gray/colored plate, which is the expected Premiere/Resolve
    // behaviour.
    #ifdef EFFECT_LUMETRI
  if (u_hslEnabled > 0.5) {
      // Convert current pixel to HSL (h in 0..1, s and l in 0..1)
      float gCmax2 = max(max(color.r, color.g), color.b);
      float gCmin2 = min(min(color.r, color.g), color.b);
      float gCDelta2 = gCmax2 - gCmin2;
      float gPixH = 0.0;
      if (gCDelta2 > 0.001) {
        if (gCmax2 == color.r) gPixH = mod((color.g - color.b) / gCDelta2, 6.0);
        else if (gCmax2 == color.g) gPixH = (color.b - color.r) / gCDelta2 + 2.0;
        else gPixH = (color.r - color.g) / gCDelta2 + 4.0;
        gPixH /= 6.0;
        if (gPixH < 0.0) gPixH += 1.0;
      }
      float gPixL = (gCmax2 + gCmin2) * 0.5;
      float gPixS = gCDelta2 > 0.001 ? gCDelta2 / (1.0 - abs(2.0 * gPixL - 1.0)) : 0.0;
      // Rec.709 luma for the L slider (matches Premiere behavior)
      float gRecLuma = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));

      // Hue mask: boundary-feathered window with wraparound support.
      // Feather is proportional to the range width (u_hslFeather percent of
      // the width, minimum 0.005 of full range) so narrow user-picked ranges
      // still produce a usable mask. The old formula had the
      // feathers inside the range which ate the inside and made
      // the mask drop to 0 at the exact range bounds.
      // u_hslFeather is the canonical hslSecondary.refine.feather field:
      // 2 (the default) is the 2 % that used to be hard-coded here.
      float gFeatherPct = u_hslFeather * 0.01;
      float gHMn = u_hslHueMin / 360.0;
      float gHMx = u_hslHueMax / 360.0;
      float gHWidth = abs(gHMx - gHMn);
      if (gHWidth > 0.999) gHWidth = 1.0;
      float gHFeather = max(0.005, gHWidth * gFeatherPct);
      float gHueMask;
      if (gHMx >= gHMn) {
        gHueMask = smoothstep(gHMn - gHFeather, gHMn, gPixH) *
                    (1.0 - smoothstep(gHMx, gHMx + gHFeather, gPixH));
      } else {
        // Wraparound: pixel is selected if it is at or above gHMn
        // OR at or below gHMx. Each side gets its own feather.
        gHueMask = max(
          smoothstep(gHMn - gHFeather, gHMn, gPixH),
          1.0 - smoothstep(gHMx, gHMx + gHFeather, gPixH)
        );
      }
      // Saturation mask: same boundary-feathered window.
      float gSMn = u_hslSatMin / 100.0;
      float gSMx = u_hslSatMax / 100.0;
      float gSWidth = abs(gSMx - gSMn);
      if (gSWidth > 0.999) gSWidth = 1.0;
      float gSFeather = max(0.005, gSWidth * gFeatherPct);
      float gSatMask = smoothstep(gSMn - gSFeather, gSMn, gPixS) *
                        (1.0 - smoothstep(gSMx, gSMx + gSFeather, gPixS));
      // Luma mask: same boundary-feathered window (Rec.709 luma).
      float gLMn = u_hslLumMin / 100.0;
      float gLMx = u_hslLumMax / 100.0;
      float gLWidth = abs(gLMx - gLMn);
      if (gLWidth > 0.999) gLWidth = 1.0;
      float gLFeather = max(0.005, gLWidth * gFeatherPct);
      float gLumMask = smoothstep(gLMn - gLFeather, gLMn, gRecLuma) *
                        (1.0 - smoothstep(gLMx, gLMx + gLFeather, gRecLuma));

      float gMask = gHueMask * gSatMask * gLumMask;

      // Refine: Denoise + Blur. Both are 0-100 sliders mapped to
      // 0-25 px box-blur radii, so a small slider movement already
      // produces a visible effect on the mask. gHSLCleanedMask does
      // a real (2r+1)^2 box average which kills single-pixel noise
      // and softens the selection edge into the surrounding image.
      // Denoise is added on top of Blur so users can pre-clean and
      // then feather in one pass.
      float gDenoiseR = floor(u_hslDenoise * 0.25); // 0..25 px
      float gBlurR    = floor(u_hslBlur    * 0.25); // 0..25 px
      float gTotalR   = min(gDenoiseR + gBlurR, 25.0);
      if (gTotalR > 0.5) {
        gMask = gHSLCleanedMask(v_texCoord, gTotalR);
      }

      // Optional inversion. Matches the panel's Invert checkbox.
      float gEffectiveMask = u_hslInvert > 0.5 ? (1.0 - gMask) : gMask;

      // Show Mask branch: render the mask instead of correction.
      // u_hslColorOrGray encodes the preview mode as 0/1/2 so we
      // can keep a single float uniform and still distinguish the
      // three Premiere/Resolve-style previews.
      if (u_hslShowMask > 0.5) {
        if (u_hslColorOrGray > 1.5) {
          // Colored: tint the masked area with the Set/Add key
          // color so the user sees the literal colour they picked
          // (or the first Add colour as a fallback). Unselected
          // pixels go to a dark plate. Brightness of the tint
          // scales with the mask so partial selections show up as
          // a partial tint instead of a hard rectangle.
          vec3 gKeyTint = u_hslKeyColor;
          color.rgb = mix(vec3(0.05), gKeyTint, gEffectiveMask * u_hslShowMaskOpacity);
        } else if (u_hslColorOrGray > 0.5) {
          // Gray: pure mask as grayscale, blended over the original
          // so the user can still see the image behind.
          color.rgb = mix(color.rgb, vec3(gEffectiveMask), u_hslShowMaskOpacity);
        } else {
          // Color: unselected pixels go to a dark plate, selected
          // pixels keep their original color. Standard Premiere/
          // Resolve mask preview.
          color.rgb = mix(vec3(0.05), color.rgb, gEffectiveMask * u_hslShowMaskOpacity);
        }
      } else if (gMask > 0.001) {
        // Apply correction: color wheel, saturation, contrast
        vec3 gOriginal = color.rgb;
        vec3 gCorrected = gOriginal;
        // Color wheel: hue rotation driven by (R-G) channel diff
        if (u_hslColorR != 0.0 || u_hslColorG != 0.0 || u_hslColorB != 0.0) {
          float gHueShift = (u_hslColorR - u_hslColorG) * 0.005;
          float gH = fract(gPixH + gHueShift + 1.0);
          float gHslS2 = gPixS;
          float gHslL2 = gPixL;
          float gQ2 = gHslL2 < 0.5 ? gHslL2 * (1.0 + gHslS2) : gHslL2 + gHslS2 - gHslL2 * gHslS2;
          float gP2 = 2.0 * gHslL2 - gQ2;
          float gRmod = gH + 1.0/3.0; if (gRmod > 1.0) gRmod -= 1.0; if (gRmod < 0.0) gRmod += 1.0;
          float gGmod = gH; if (gGmod > 1.0) gGmod -= 1.0; if (gGmod < 0.0) gGmod += 1.0;
          float gBmod = gH - 1.0/3.0; if (gBmod > 1.0) gBmod -= 1.0; if (gBmod < 0.0) gBmod += 1.0;
          float gRout, gGout, gBout;
          if (gRmod < 1.0/6.0) gRout = gP2 + (gQ2 - gP2) * 6.0 * gRmod;
          else if (gRmod < 1.0/2.0) gRout = gQ2;
          else if (gRmod < 2.0/3.0) gRout = gP2 + (gQ2 - gP2) * (2.0/3.0 - gRmod) * 6.0;
          else gRout = gP2;
          if (gGmod < 1.0/6.0) gGout = gP2 + (gQ2 - gP2) * 6.0 * gGmod;
          else if (gGmod < 1.0/2.0) gGout = gQ2;
          else if (gGmod < 2.0/3.0) gGout = gP2 + (gQ2 - gP2) * (2.0/3.0 - gGmod) * 6.0;
          else gGout = gP2;
          if (gBmod < 1.0/6.0) gBout = gP2 + (gQ2 - gP2) * 6.0 * gBmod;
          else if (gBmod < 1.0/2.0) gBout = gQ2;
          else if (gBmod < 2.0/3.0) gBout = gP2 + (gQ2 - gP2) * (2.0/3.0 - gBmod) * 6.0;
          else gBout = gP2;
          gCorrected = vec3(gRout, gGout, gBout);
        }
        // Saturation: blend toward luma.
        if (u_hslSaturation != 0.0) {
          float gSatGray = dot(gCorrected, vec3(0.2126, 0.7152, 0.0722));
          float gSatK = 1.0 + u_hslSaturation * 0.015;
          gCorrected = mix(vec3(gSatGray), gCorrected, gSatK);
        }
        // Contrast with pivot at 0.5.
        if (u_hslContrast != 0.0) {
          gCorrected = (gCorrected - 0.5) * (1.0 + u_hslContrast * 0.015) + 0.5;
        }
        // Temperature: warm/cool shift. Positive = warmer, negative = cooler.
        if (u_hslTemperature != 0.0) {
          float gTempK = u_hslTemperature * 0.008;
          gCorrected.r += gTempK * (1.0 - gCorrected.r);
          gCorrected.b -= gTempK * (1.0 - gCorrected.b);
        }
        // Tint: green <-> magenta.
        if (u_hslTint != 0.0) {
          float gTintK = u_hslTint * 0.006;
          gCorrected.g -= gTintK * (1.0 - gCorrected.g);
          gCorrected.r += gTintK * 0.5 * (1.0 - gCorrected.r);
          gCorrected.b += gTintK * 0.5 * (1.0 - gCorrected.b);
        }
        // Sharpen: unsharp mask on the corrected pixel. 3x3 box blur
        // against the source texture at v_texCoord then add the
        // high-frequency difference back. Kept cheap because it runs
        // after the mask and only on masked pixels.
        if (u_hslSharpen > 0.5) {
          vec2 gShPx = u_texelSize;
          vec3 gShBlur = vec3(0.0);
          gShBlur += texture2D(u_texture, v_texCoord + vec2(-gShPx.x, -gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( 0.0,   -gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( gShPx.x, -gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2(-gShPx.x,  0.0  )).rgb;
          gShBlur += texture2D(u_texture, v_texCoord).rgb * 4.0;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( gShPx.x,  0.0  )).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2(-gShPx.x,  gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( 0.0,    gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( gShPx.x,  gShPx.y)).rgb;
          gShBlur /= 12.0;
          float gShAmount = u_hslSharpen * 0.01;
          gCorrected += (gCorrected - gShBlur) * gShAmount;
          gCorrected = clamp(gCorrected, 0.0, 1.0);
        }
        // Final composite: lerp by mask.
        color.rgb = mix(gOriginal, gCorrected, gEffectiveMask);
      }
    }
#endif

    // ===== GLOBAL HSL SECONDARY CORRECTION =====
    if (u_globalCorrectionR != 0.0 || u_globalCorrectionG != 0.0 || u_globalCorrectionB != 0.0 ||
        u_globalCorrectionTemp != 0.0 || u_globalCorrectionTint != 0.0 ||
        u_globalCorrectionContrast != 0.0 || u_globalCorrectionSat != 0.0) {
      // HSL key-based selection (simplified: apply to all pixels weighted by hue proximity)
      float gHslH = u_globalHslH / 360.0;
      float gHslS = u_globalHslS / 100.0;
      float gHslL = u_globalHslL / 100.0;

      // Convert current pixel to HSL-like
      float gCmax = max(max(color.r, color.g), color.b);
      float gCmin = min(min(color.r, color.g), color.b);
      float gCDelta = gCmax - gCmin;
      float gPixH = 0.0;
      if (gCDelta > 0.001) {
        if (gCmax == color.r) gPixH = mod((color.g - color.b) / gCDelta, 6.0);
        else if (gCmax == color.g) gPixH = (color.b - color.r) / gCDelta + 2.0;
        else gPixH = (color.r - color.g) / gCDelta + 4.0;
        gPixH /= 6.0;
        if (gPixH < 0.0) gPixH += 1.0;
      }
      float gPixL = (gCmax + gCmin) * 0.5;
      float gPixS = gCDelta > 0.001 ? gCDelta / (1.0 - abs(2.0 * gPixL - 1.0)) : 0.0;

      // Proximity weight based on hue distance
      float gHueDist = abs(gPixH - gHslH);
      if (gHueDist > 0.5) gHueDist = 1.0 - gHueDist;
      float gHueWeight = 1.0 - smoothstep(0.0, 0.15, gHueDist);

      // Saturation/Luminance range weights
      float gSatWeight = 1.0 - smoothstep(0.0, 0.3, abs(gPixS - gHslS));
      float gLumWeight = 1.0 - smoothstep(0.0, 0.3, abs(gPixL - gHslL));

      float gMaskWeight = gHueWeight * gSatWeight * gLumWeight;

      if (gMaskWeight > 0.01) {
        // Apply color correction
        color.r += (u_globalCorrectionR * 0.01 + u_globalCorrectionTemp * 0.0008) * gMaskWeight;
        color.g += (u_globalCorrectionG * 0.01 + u_globalCorrectionTint * 0.0006) * gMaskWeight;
        color.b += (u_globalCorrectionB * 0.01 - u_globalCorrectionTemp * 0.001) * gMaskWeight;

        // Contrast
        if (u_globalCorrectionContrast != 0.0) {
          color.rgb = mix(color.rgb, (color.rgb - 0.5) * (1.0 + u_globalCorrectionContrast * 0.04) + 0.5, gMaskWeight);
        }

        // Saturation
        if (u_globalCorrectionSat != 0.0) {
          float gCorrGray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
          float gCorrSatFactor = 1.0 + u_globalCorrectionSat * 0.01;
          color.rgb = mix(color.rgb, mix(vec3(gCorrGray), color.rgb, gCorrSatFactor), gMaskWeight);
        }
      }
    }

    // Global Vignette
    if (u_globalVigAmount != 0.0) {
      vec2 gCentered = v_texCoord - vec2(0.5);
      float gRoundF = 1.0 + (u_globalVigRoundness / 100.0);
      vec2 gAdjusted = gCentered * vec2(1.0, gRoundF);
      float gDist = length(gAdjusted) * 2.0;
      float gInner = u_globalVigMidpoint / 100.0;
      float gFeatherN = u_globalVigFeather / 100.0;
      float gOuter = min(1.0, gInner + gFeatherN);
      // Same corrected semantics as the per-clip vignette: darkens edges.
      float gVig = smoothstep(gInner, gOuter, gDist);
      if (u_globalVigInvert > 0.5) gVig = 1.0 - gVig;
      float gNormAmt = u_globalVigAmount / 100.0;
      if (gNormAmt > 0.0) {
        color.rgb *= (1.0 - gVig * gNormAmt);
      } else {
        color.rgb = color.rgb + (1.0 - color.rgb) * gVig * abs(gNormAmt);
      }
    }
  }

  color = clamp(color, 0.0, 1.0);
  gl_FragColor = vec4(color, texColor.a);
}
`;

// ============================================
// HELPER FUNCTIONS
// ============================================


