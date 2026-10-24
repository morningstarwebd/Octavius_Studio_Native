export const UNIFORMS = `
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
      color += texture2D(u_texture, sampleUV) * weight;`;
