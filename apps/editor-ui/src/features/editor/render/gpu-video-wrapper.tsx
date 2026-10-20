"use client";

import React, { useState, useEffect, useRef, useCallback, useMemo, useLayoutEffect } from "react";

// Import curve modules for LUT generation
import {
  generateLUTFromUI,
  createIdentityLUT,
  validateLUT,
  createCurveTextureData,
  DEFAULT_LUT_CONFIG
} from "@/lib/curves/curve-lut";
import {
  validatePoints
} from "@/lib/curves/monotone-cubic";
import type { LumetriColorParams } from "../engine/lumetri-types";

// Import shared grading utilities - CANONICAL MATH SOURCE
// All grading logic should eventually use these helpers for parity
import {
  computeTonalWeights,
  computeVignetteMask,
  wheelPositionToBias,
  getAllGradingSnippets
} from "./grading";
import { dbg, dbgThrottled } from "../utils/debug-logger";
import { webglTracker } from "./webgl-tracker";
import { diagnostics, DiagLevel } from "./diagnostics";
import { phaseTimer } from "./phase-timer";
import { rafMonitor } from "./raf-monitor";
import { getAdaptiveResolutionController } from "./adaptive-resolution";

// ============================================
// NOTE: This file is being migrated to use shared grading helpers.
// The grading/* modules contain the canonical math that must be used
// for preview, engine, and fallback to produce identical results.
// ============================================

// ============================================
// LUT GENERATION HELPER
// ============================================

/**
 * Generate curve LUT data from control points
 * Returns Float32Array suitable for WebGL texture
 * 
 * @param points - Control points in UI format {x: 0-255, y: 0-255}
 * @param isCircular - Whether curve wraps around (for hue)
 * @param size - LUT size (default 512)
 */
export function generateCurveTextureData(
  points: { x: number; y: number }[],
  isCircular: boolean = false,
  size: number = 512
): Float32Array {
  if (!points || points.length === 0) {
    return createIdentityLUT(size);
  }
  
  const lut = generateLUTFromUI(points, {
    size,
    isCircular
  });
  
  return validateLUT(lut);
}

/**
 * Create WebGL texture from LUT data
 */
export function createLUTTexture(
  gl: WebGLRenderingContext,
  data: Float32Array,
  width: number = 512,
  height: number = 1
): WebGLTexture | null {
  const texture = gl.createTexture();
  if (!texture) return null;
  webglTracker.trackCreate("textures", "gpu-wrapper");
  
  gl.bindTexture(gl.TEXTURE_2D, texture);
  
  // Use RGBA16F for precision (if available)
  const ext = gl.getExtension('OES_texture_float');
  const halfFloatExt = gl.getExtension('OES_texture_half_float');
  
  if (ext || halfFloatExt) {
    // Use float texture
    gl.texImage2D(
      gl.TEXTURE_2D, 
      0, 
      gl.RGBA, 
      width, 
      height, 
      0, 
      gl.RGBA, 
      halfFloatExt ? halfFloatExt.HALF_FLOAT_OES : gl.FLOAT, 
      data
    );
  } else {
    // Fallback to unsigned byte (lower precision)
    const byteData = new Uint8Array(data.length * 4);
    for (let i = 0; i < data.length; i++) {
      byteData[i * 4 + 0] = Math.round(Math.max(0, Math.min(1, data[i])) * 255);
      byteData[i * 4 + 1] = 0;
      byteData[i * 4 + 2] = 0;
      byteData[i * 4 + 3] = 255;
    }
    gl.texImage2D(
      gl.TEXTURE_2D, 
      0, 
      gl.RGBA, 
      width, 
      height, 
      0, 
      gl.RGBA, 
      gl.UNSIGNED_BYTE, 
      byteData
    );
  }
  
  // Linear filtering for smooth interpolation
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  
  return texture;
}

// Tolerant hex parser for the HSL Secondary "Set" / "Add" colour
// swatch. Accepts "#rgb", "#rrggbb", "rgb(r,g,b)" and falls back
// to a neutral mid-magenta when the value is missing or unparsable
// so the shader always has a valid vec3 to read.
function parseHexColor(input: string | null | undefined): { r: number; g: number; b: number } {
  if (!input || typeof input !== "string") return { r: 1, g: 0, b: 1 };
  const s = input.trim();
  if (s.startsWith("#")) {
    let hex = s.slice(1);
    if (hex.length === 3) {
      hex = hex.split("").map((c) => c + c).join("");
    }
    if (hex.length === 6 && /^[0-9a-fA-F]{6}$/.test(hex)) {
      return {
        r: parseInt(hex.slice(0, 2), 16) / 255,
        g: parseInt(hex.slice(2, 4), 16) / 255,
        b: parseInt(hex.slice(4, 6), 16) / 255,
      };
    }
    return { r: 1, g: 0, b: 1 };
  }
  const m = s.match(/^rgba?\(([^)]+)\)$/i);
  if (m) {
    const parts = m[1].split(",").map((p) => parseFloat(p.trim()));
    if (parts.length >= 3 && parts.every((n) => Number.isFinite(n))) {
      return {
        r: Math.min(1, Math.max(0, parts[0] / 255)),
        g: Math.min(1, Math.max(0, parts[1] / 255)),
        b: Math.min(1, Math.max(0, parts[2] / 255)),
      };
    }
  }
  return { r: 1, g: 0, b: 1 };
}

export interface GpuVideoWrapperProps {
  children: React.ReactNode;
  width: number;
  height: number;
  effects?: Array<{
    /** Instance identity. Two same-kind effects on one clip differ ONLY by
     *  this id, so it is what keeps their passes independent — without it the
     *  GPU path can only key state by `kind` and collapses duplicates. */
    id?: string;
    kind: string;
    params: Record<string, unknown>;
    enabled?: boolean;
  }>;
  className?: string;
  cssFilter?: string;
  globalGrading?: {
    enabled: boolean;
    params: Record<string, unknown>;
  };
  maskStyle?: React.CSSProperties;
}

// ============================================
// VERTEX SHADER
// ============================================
const VERTEX_SHADER = `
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
const FRAGMENT_SHADER = `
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

/** Returns a typed view of an optional params object (runtime-equivalent to `value || {}`). */
function paramsView<T extends object>(value: T | undefined | null): T {
  return (value || {}) as T;
}

/** Type of the per-effect params bag: canonical nested Lumetri schema plus
 *  legacy flat-key fallbacks that old saves may still carry. */
type EffectParams = Partial<LumetriColorParams> & Record<string, unknown>;

function buildCssFilter(effects: GpuVideoWrapperProps["effects"]) {
  const filters: string[] = [];
  if (!effects?.length) return "";
  
  for (const e of effects) {
    if (!e.enabled) continue;
    const p: EffectParams = e.params || {};
    
    if (e.kind === "brightness") filters.push(`brightness(${((p.brightness as number | null | undefined) ?? 100)/100})`);
    if (e.kind === "contrast") filters.push(`contrast(${((p.contrast as number | null | undefined) ?? 100)/100})`);
    if (e.kind === "saturation") filters.push(`saturate(${((p.saturation as number | null | undefined) ?? 100)/100})`);
    if (e.kind === "sepia") filters.push(`sepia(${p.amount || 50}%)`);
    if (e.kind === "invert") filters.push(`invert(${p.amount || 100}%)`);
    if (e.kind === "hueRotate") filters.push(`hue-rotate(${p.degrees || 0}deg)`);
    if (e.kind === "color-balance") {
      // Three-way color balance - CSS cannot properly implement, so skip filter
      // GPU shader will handle this properly
    }
    if (e.kind === "tint") {
      // Tint - luminance-driven two-color interpolation requires pixel math
      // GPU shader handles this properly
    }
  }
  
  return filters.join(" ");
}

/** The subset of uniforms that are per-effect-instance rather than
 *  per-frame/global. One of these is computed for EACH enabled effect in the
 *  stack and consumed by one shader pass — see `getEffectUniforms`. */
export type EffectPassUniforms = Pick<ReturnType<typeof makeBaseEffectUniforms>,
  "kind" | "brightness" | "contrast" | "saturation"
  | "temp" | "tint" | "sat" | "exp" | "con" | "high" | "shadow" | "white" | "black"
  | "shadowsR" | "shadowsG" | "shadowsB"
  | "midtonesR" | "midtonesG" | "midtonesB"
  | "highlightsR" | "highlightsG" | "highlightsB"
  | "shadowTintR" | "shadowTintG" | "shadowTintB"
  | "highlightTintR" | "highlightTintG" | "highlightTintB"
  | "vibrance" | "sharpen" | "fadedFilm" | "creativeSaturation" | "tintBalance"
  | "hslEnabled" | "hslHueMin" | "hslHueMax" | "hslSatMin" | "hslSatMax"
  | "hslLumMin" | "hslLumMax" | "hslColorR" | "hslColorG" | "hslColorB"
  | "hslSaturation" | "hslContrast" | "hslTemperature" | "hslTint" | "hslSharpen"
  | "hslShowMask" | "hslColorOrGray" | "hslInvert" | "hslShowMaskOpacity"
  | "hslDenoise" | "hslBlur" | "hslFeather" | "hslKeyColorR" | "hslKeyColorG" | "hslKeyColorB"
  | "vignetteEnabled" | "vignetteAmount" | "vignetteMidpoint" | "vignetteRoundness"
  | "vignetteFeather" | "vignetteInvert"
  | "asccdlEnabled" | "asccdlSlopeR" | "asccdlSlopeG" | "asccdlSlopeB"
  | "asccdlOffsetR" | "asccdlOffsetG" | "asccdlOffsetB"
  | "asccdlPowerR" | "asccdlPowerG" | "asccdlPowerB" | "asccdlSaturation"
  | "asccdlMaskCount" | "asccdlMaskEnabled" | "asccdlMaskType" | "asccdlMaskCenterX"
  | "asccdlMaskCenterY" | "asccdlMaskRadiusX" | "asccdlMaskRadiusY"
  | "asccdlMaskWidth" | "asccdlMaskHeight" | "asccdlMaskFeather"
  | "asccdlMaskOpacity" | "asccdlMaskExpansion" | "asccdlMaskInverted" | "asccdlMaskPoints"
  | "colorBalanceShadowR" | "colorBalanceShadowG" | "colorBalanceShadowB"
  | "colorBalanceMidtoneR" | "colorBalanceMidtoneG" | "colorBalanceMidtoneB"
  | "colorBalanceHighlightR" | "colorBalanceHighlightG" | "colorBalanceHighlightB"
  | "colorBalancePreserveLuma" | "colorBalanceViewMode"
  | "highContrastThreshold" | "highContrastSoftness"
  | "tintEnabled" | "tintBlack" | "tintWhite" | "tintAmount"
  | "extractEnabled" | "extractBlack" | "extractWhite" | "extractSoftness" | "extractInvert"
  | "cameraBlurEnabled" | "cameraBlurPercent"
  | "gaussianBlurEnabled" | "gaussianBlurRadius" | "gaussianBlurDimensions" | "gaussianBlurRepeatEdge"
  | "directionalBlurEnabled" | "directionalBlurAngle" | "directionalBlurLength"
  | "reduceFlickerEnabled" | "reduceFlickerSoftness"
  | "unsharpMaskEnabled" | "unsharpMaskAmount" | "unsharpMaskRadius" | "unsharpMaskThreshold"
  | "standaloneSharpenEnabled" | "standaloneSharpenAmount"
  | "lightingEnabled" | "lightingIntensity" | "lightingAmbient" | "lightingType"
  | "lightingColorR" | "lightingColorG" | "lightingColorB"
  | "inputLut"
  | "rgbCurveCounts" | "rgbCurvePts" | "hueSatCurvePoints"
  | "hueSatCurvesActive" | "hueVsLumaActive"
  | "effectId"
>;

/** The neutral value of every per-instance effect uniform. A pass for an
 *  instance that is NOT of a given kind must leave that kind switched off. */
function makeBaseEffectUniforms() {
  return {
    effectId: "" as string,
    kind: "" as string,
    inputLut: 0,
    temp: 0, tint: 0, sat: 100, exp: 0, con: 0,
    high: 0, shadow: 0, white: 0, black: 0,
    shadowsR: 0, shadowsG: 0, shadowsB: 0,
    midtonesR: 0, midtonesG: 0, midtonesB: 0,
    highlightsR: 0, highlightsG: 0, highlightsB: 0,
    shadowTintR: 0, shadowTintG: 0, shadowTintB: 0,
    highlightTintR: 0, highlightTintG: 0, highlightTintB: 0,
    vibrance: 0, sharpen: 0, fadedFilm: 0,
    creativeSaturation: 100,
    tintBalance: 0,
    hslEnabled: 0, hslHueMin: 0, hslHueMax: 360,
    hslSatMin: 0, hslSatMax: 100, hslLumMin: 0, hslLumMax: 100,
    hslColorR: 0, hslColorG: 0, hslColorB: 0,
    hslSaturation: 0, hslContrast: 0, hslTemperature: 0, hslTint: 0, hslSharpen: 0,
    hslShowMask: 0, hslColorOrGray: 0, hslInvert: 0, hslShowMaskOpacity: 0.85,
    hslDenoise: 0, hslBlur: 0, hslFeather: 2,
    hslKeyColorR: 1, hslKeyColorG: 0, hslKeyColorB: 1,
    vignetteEnabled: 0, vignetteAmount: 0, vignetteMidpoint: 50,
    vignetteRoundness: 0, vignetteFeather: 50, vignetteInvert: false,
    asccdlEnabled: 0, asccdlSlopeR: 1, asccdlSlopeG: 1, asccdlSlopeB: 1,
    asccdlOffsetR: 0, asccdlOffsetG: 0, asccdlOffsetB: 0,
    asccdlPowerR: 1, asccdlPowerG: 1, asccdlPowerB: 1,
    asccdlSaturation: 1,
    asccdlMaskCount: 0,
    asccdlMaskEnabled: [] as boolean[],
    asccdlMaskType: [] as string[],
    asccdlMaskCenterX: [] as number[],
    asccdlMaskCenterY: [] as number[],
    asccdlMaskRadiusX: [] as number[],
    asccdlMaskRadiusY: [] as number[],
    asccdlMaskWidth: [] as number[],
    asccdlMaskHeight: [] as number[],
    asccdlMaskFeather: [] as number[],
    asccdlMaskOpacity: [] as number[],
    asccdlMaskExpansion: [] as number[],
    asccdlMaskInverted: [] as boolean[],
    asccdlMaskPoints: [] as {x: number; y: number}[][],
    brightness: 1, contrast: 1, saturation: 1,
    colorBalanceShadowR: 0, colorBalanceShadowG: 0, colorBalanceShadowB: 0,
    colorBalanceMidtoneR: 0, colorBalanceMidtoneG: 0, colorBalanceMidtoneB: 0,
    colorBalanceHighlightR: 0, colorBalanceHighlightG: 0, colorBalanceHighlightB: 0,
    colorBalancePreserveLuma: true,
    colorBalanceViewMode: 0,
    highContrastThreshold: 50,
    highContrastSoftness: 20,
    tintEnabled: 0,
    tintBlack: [0, 0, 0] as number[],
    tintWhite: [1, 1, 1] as number[],
    tintAmount: 1,
    extractEnabled: 0,
    extractBlack: 0,
    extractWhite: 255,
    extractSoftness: 0,
    extractInvert: 0,
    cameraBlurEnabled: 0,
    cameraBlurPercent: 0,
    gaussianBlurEnabled: 0,
    gaussianBlurRadius: 0,
    gaussianBlurDimensions: 0,
    gaussianBlurRepeatEdge: 1,
    directionalBlurEnabled: 0,
    directionalBlurAngle: 0,
    directionalBlurLength: 10,
    reduceFlickerEnabled: 0,
    reduceFlickerSoftness: 0,
    unsharpMaskEnabled: 0,
    unsharpMaskAmount: 0,
    unsharpMaskRadius: 1.0,
    unsharpMaskThreshold: 0,
    standaloneSharpenEnabled: 0,
    standaloneSharpenAmount: 0,
    lightingEnabled: 0,
    lightingIntensity: 100,
    lightingAmbient: 30,
    lightingType: 0,
    lightingColorR: 1,
    lightingColorG: 1,
    lightingColorB: 1,
    rgbCurves: {
      master: [] as {x: number; y: number}[],
      red: [] as {x: number; y: number}[],
      green: [] as {x: number; y: number}[],
      blue: [] as {x: number; y: number}[],
    },
    rgbCurveCounts: [0, 0, 0, 0] as number[],
    rgbCurvePts: [[], [], [], []] as { x: number; y: number }[][],
    hueSatCurvePoints: [] as { x: number; y: number }[][],
    hueSatCurvesActive: 0,
    hueVsLumaActive: 0,
    // ── Frame-global grading (NOT per-instance) ──
    globalEnabled: 0,
    globalTemperature: 0, globalTint: 0, globalSaturation: 1,
    globalExposure: 0, globalContrast: 0,
    globalHighlights: 0, globalShadows: 0, globalWhites: 0, globalBlacks: 0,
    globalShadowsR: 0, globalShadowsG: 0, globalShadowsB: 0,
    globalMidtonesR: 0, globalMidtonesG: 0, globalMidtonesB: 0,
    globalHighlightsR: 0, globalHighlightsG: 0, globalHighlightsB: 0,
    globalVigAmount: 0, globalVigMidpoint: 50, globalVigRoundness: 0,
    globalVigFeather: 50, globalVigInvert: 0,
    globalCreativeSaturation: 100, globalVibrance: 0, globalFadedFilm: 0,
    globalSharpen: 0,
    globalShadowTintR: 0, globalShadowTintG: 0, globalShadowTintB: 0,
    globalHighlightTintR: 0, globalHighlightTintG: 0, globalHighlightTintB: 0,
    globalTintBalance: 0,
    globalRgbCurveMaster: 0, globalRgbCurveRed: 0, globalRgbCurveGreen: 0, globalRgbCurveBlue: 0,
    globalHslH: 0, globalHslS: 50, globalHslL: 50,
    globalCorrectionR: 0, globalCorrectionG: 0, globalCorrectionB: 0,
    globalCorrectionTemp: 0, globalCorrectionTint: 0,
    globalCorrectionContrast: 0, globalCorrectionSat: 0,
  };
}

/** The effect kinds the WebGL path renders. Anything else is either CSS-only
 *  (`buildCssFilter`) or handled by a dedicated component. */
const GPU_EFFECT_KINDS = new Set([
  "lumetri-color",
  "asc-cdl",
  "brightness",
  "contrast",
  "saturation",
  "color-balance",
  "tint",
  "extract",
  "sharpen",
  "camera-blur",
  "gaussian-blur",
  "directional-blur",
  "reduce-interlace-flicker",
  "unsharp-mask",
  "lighting-effects",
]);

/** Compute the per-instance uniforms for ONE effect.
 *
 *  This is the multi-pass replacement for the old "one slot per kind"
 *  accumulator. The contract (parity with the native/export path
 *  `render_effect_stack` in native-export-runtime/crates/gpu/src/executor.rs):
 *
 *    - every ENABLED effect instance produces exactly one `EffectPassUniforms`,
 *      in authored stack order;
 *    - a pass carries ONLY its own instance's parameters — it starts from the
 *      neutral base and never inherits a sibling's state, so two same-kind
 *      instances can no longer overwrite each other;
 *    - `kind` travels with the pass so the fragment shader can select the arm
 *      for this instance instead of guessing from a shared scalar.
 */
export function getOneEffectUniforms(e: NonNullable<GpuVideoWrapperProps["effects"]>[number]): EffectPassUniforms {
  const r = makeBaseEffectUniforms();
  r.effectId = String(e.id ?? "");
  r.kind = e.kind;
  if (!e.enabled) return r;
  const p: EffectParams = e.params || {};

  if (e.kind === "lumetri-color") {
      const basic = paramsView(p.basicCorrection?.light);
      const wb = paramsView(p.basicCorrection?.whiteBalance);
      const wheels = paramsView(p.colorWheelsAndMatch);
      const creative = paramsView(p.creative?.adjustments);
      const hsl = paramsView(p.hslSecondary);
      const hslCorr = paramsView(hsl.correction);
      const vignette = paramsView(p.vignette);
      
      // White balance - use nullish coalescing to handle 0 correctly
      r.temp = wb.temperature ?? 0;
      r.tint = wb.tint ?? 0;
      r.sat = wb.saturation === undefined ? 100 : Number(wb.saturation);
      
      // Basic corrections
      r.exp = basic.exposure || 0;
      r.con = (basic.contrast || 0) / 100;
      r.high = basic.highlights || 0;
      r.shadow = basic.shadows || 0;
      r.white = basic.whites || 0;
      r.black = basic.blacks || 0;

      // Input LUT
      const lutMap: Record<string, number> = {
        "none": 0,
        "arri-logc": 1,
        "arri-logc2-rec709": 2,
        "sony-slog": 3,
        "sony-slog2": 4,
        "canon-clog": 5,
        "canon-clog3": 6,
        "red-log": 7,
        "red-log3g10": 8,
        "panasonic-vlog": 9,
        "fuji-flog": 10,
        "dji-dlog": 11,
      };
      r.inputLut = lutMap[p.basicCorrection?.inputLut ?? "none"] || 0;

      // Color wheels (shadows, midtones, highlights)
      r.shadowsR = wheels.shadows?.r || 0;
      r.shadowsG = wheels.shadows?.g || 0;
      r.shadowsB = wheels.shadows?.b || 0;
      r.midtonesR = wheels.midtones?.r || 0;
      r.midtonesG = wheels.midtones?.g || 0;
      r.midtonesB = wheels.midtones?.b || 0;
      r.highlightsR = wheels.highlights?.r || 0;
      r.highlightsG = wheels.highlights?.g || 0;
      r.highlightsB = wheels.highlights?.b || 0;
      
      // Creative - support BOTH nested and flattened param paths
      r.vibrance = creative.vibrance ?? (p["creative.adjustments.vibrance"] as number | undefined) ?? 0;
      r.sharpen = Number(creative.sharpen ?? (p["creative.adjustments.sharpen"] as number | undefined) ?? 0);
      r.fadedFilm = creative.fadedFilm ?? (p["creative.adjustments.fadedFilm"] as number | undefined) ?? 0;
      r.creativeSaturation = Number(creative.saturation ?? (p["creative.adjustments.saturation"] as number | undefined) ?? 100);
      
      // Shadow and Highlight tint - check nested object first (not flat keys)
      const creativeObj = paramsView(p.creative);
      const shadowTintR = creativeObj.shadowTint?.r ?? (p["creative.shadowTint.r"] as number | undefined) ?? 0;
      const shadowTintG = creativeObj.shadowTint?.g ?? (p["creative.shadowTint.g"] as number | undefined) ?? 0;
      const shadowTintB = creativeObj.shadowTint?.b ?? (p["creative.shadowTint.b"] as number | undefined) ?? 0;
      const highlightTintR = creativeObj.highlightTint?.r ?? (p["creative.highlightTint.r"] as number | undefined) ?? 0;
      const highlightTintG = creativeObj.highlightTint?.g ?? (p["creative.highlightTint.g"] as number | undefined) ?? 0;
      const highlightTintB = creativeObj.highlightTint?.b ?? (p["creative.highlightTint.b"] as number | undefined) ?? 0;
      
      r.shadowTintR = shadowTintR;
      r.shadowTintG = shadowTintG;
      r.shadowTintB = shadowTintB;
      r.highlightTintR = highlightTintR;
      r.highlightTintG = highlightTintG;
      r.highlightTintB = highlightTintB;
      r.tintBalance = creativeObj.tintBalance ?? (p["creative.tintBalance"] as number | undefined) ?? 0;
      
// RGB Curves - read from points array
      const curves = paramsView(p.curves);
      const rgbCurves = paramsView(curves.rgbCurves);
      
      // Helper to calculate curve influence based on points
      // TRUE RGB curves (locked decision): per-channel piecewise-linear
      // through the actual control points. Points arrive in 0..255 UI space;
      // normalize to 0..1, sort by x, cap 8 per channel (matches the native
      // WGSL/CPU contract exactly).
      const normCurve = (points: {x?: number; y?: number}[] | undefined) => {
        if (!points || !Array.isArray(points) || points.length === 0) return [] as { x: number; y: number }[];
        return points
          .filter(p => p && typeof p === "object" && p.x !== undefined && p.y !== undefined)
          .map(p => ({ x: (p.x ?? 0) / 255, y: (p.y ?? 128) / 255 }))
          .sort((a, b) => a.x - b.x)
          .slice(0, 8);
      };
      const mcPts = normCurve(rgbCurves.master?.points);
      const rcPts = normCurve(rgbCurves.red?.points);
      const gcPts = normCurve(rgbCurves.green?.points);
      const bcPts = normCurve(rgbCurves.blue?.points);
      r.rgbCurveCounts = [mcPts.length, rcPts.length, gcPts.length, bcPts.length];
      r.rgbCurvePts = [mcPts, rcPts, gcPts, bcPts];
      
      // Hue vs Saturation Curves - extract points from all 5 curve types
      // 0: hueVsSat, 1: hueVsHue, 2: hueVsLuma, 3: lumaVsSat, 4: satVsSat
      const hueSatCurvePoints: { x: number; y: number }[][] = [[], [], [], [], []];
      const hueSatCurves = curves.hueSatCurves;
      
      // FIX: Compute whether curves actually deviate from neutral (y=128)
      // Only trigger grading pipeline if curves have real modifications
      let hueSatCurvesActive = 0;

      if (hueSatCurves?.enabled) {
        const curveKeys = ['hueVsSat', 'hueVsHue', 'hueVsLuma', 'lumaVsSat', 'satVsSat'];

        for (let curveIdx = 0; curveIdx < 5; curveIdx++) {
          const key = curveKeys[curveIdx] as keyof typeof hueSatCurves;
          const curveData = (hueSatCurves as any)[key];

          if (curveData && curveData.points && Array.isArray(curveData.points)) {
            const points = curveData.points as { x?: number; y?: number }[];
            // FIX: Mark active if ANY points exist (not just non-neutral).
            // A 3-point kernel at y=128 has all-neutral points, but the curve
            // still needs processing. Without this, the entire grading pipeline
            // (temperature, tint, exposure, etc.) gets skipped.
            if (points.length > 0) hueSatCurvesActive = 1;
            
            // Sort points by x coordinate for proper interpolation
            const sortedPoints = [...points]
              .filter(p => p.x !== undefined && p.y !== undefined)
              .sort((a, b) => (a.x ?? 0) - (b.x ?? 0));
            
            hueSatCurvePoints[curveIdx] = sortedPoints.map(p => ({
              x: p.x ?? 0,
              y: p.y ?? 128
            }));
          }
        }
      }
      
      r.hueSatCurvePoints = hueSatCurvePoints;
      r.hueSatCurvesActive = hueSatCurvesActive;
      
      // FIX: Compute per-curve active flag for Hue vs Luma specifically
      // Mark active if points exist (same logic as hueSatCurvesActive)
      let hueVsLumaActive = 0;
      if (hueSatCurvePoints[2] && hueSatCurvePoints[2].length > 0) {
        hueVsLumaActive = 1;
      }
      r.hueVsLumaActive = hueVsLumaActive;
      
      // HSL Secondary — the panel's checkbox displays `true` as the fallback
      // and only persists on explicit toggle, so absent means enabled (the
      // panel convention `enabled !== false`, see color-grading-pipeline).
      r.hslEnabled = hsl.enabled !== false ? 1 : 0;
      r.hslHueMin = hsl.selector?.hueRange?.min ?? 0;
      r.hslHueMax = hsl.selector?.hueRange?.max ?? 360;
      r.hslSatMin = hsl.selector?.saturationRange?.min ?? 0;
      r.hslSatMax = hsl.selector?.saturationRange?.max ?? 100;
      r.hslLumMin = hsl.selector?.lumaRange?.min ?? 0;
      r.hslLumMax = hsl.selector?.lumaRange?.max ?? 100;
      r.hslColorR = hslCorr.color?.r ?? 0;
      r.hslColorG = hslCorr.color?.g ?? 0;
      r.hslColorB = hslCorr.color?.b ?? 0;
      r.hslSaturation = hslCorr.saturation ?? 0;
      r.hslContrast = hslCorr.contrast ?? 0;
      r.hslTemperature = hslCorr.temperature ?? 0;
      r.hslTint = hslCorr.tint ?? 0;
      r.hslSharpen = hslCorr.sharpen ?? 0;
      // Default the mask preview to ON and Gray if the stored params
      // are missing those fields. Old saves / legacy defaults had
      // showMask=false which made the entire HSL block look broken
      // because the user never saw a mask. The HSL defaults file
      // also defaults to true, so this is just defense-in-depth.
      const gShowMask = hslCorr.showMask === undefined ? true : !!hslCorr.showMask;
      const gColorOrGray = hslCorr.colorOrGray === "colored" ? 2 : hslCorr.colorOrGray === "gray" ? 1 : 1;
      r.hslShowMask = gShowMask ? 1 : 0;
      r.hslColorOrGray = gColorOrGray;
      r.hslInvert = hslCorr.invertMask ? 1 : 0;
      r.hslShowMaskOpacity = 1.0;
      r.hslDenoise = hsl.refine?.denoise ?? 0;
      r.hslBlur = hsl.refine?.blur ?? 0;
      // Feather is a percentage of the key range width. The default (2) is
      // the value the shader used to hard-code, so the shipped look is
      // unchanged; old saves without the field fall back to the same number.
      r.hslFeather = hsl.refine?.feather ?? 2;
      // The Colored preview tints the mask with the actual Set key
      // colour (or the most recent Add colour as a fallback).
      // We parse the CSS hex string once on the JS side so the
      // shader can read it as a plain vec3 in linear space.
      const gKeyHex: string = (hsl.key?.setColor as string) || (hsl.key?.addColors?.[0] as string) || "";
      const gKeyRgb = parseHexColor(gKeyHex);
      r.hslKeyColorR = gKeyRgb.r;
      r.hslKeyColorG = gKeyRgb.g;
      r.hslKeyColorB = gKeyRgb.b;
      
      // Vignette — same panel convention: `enabled !== false` means enabled.
      // The checkbox fallback shows true but never persists until toggled,
      // so absent must not disable the section.
      r.vignetteEnabled = vignette.enabled !== false ? 1 : 0;
      r.vignetteAmount = vignette.amount || 0;
      r.vignetteMidpoint = vignette.midpoint || 50;
      r.vignetteRoundness = vignette.roundness || 0;
      r.vignetteFeather = vignette.feather || 50;
      r.vignetteInvert = vignette.invert || false;
  } else if (e.kind === "asc-cdl") {
      // Enable ASC CDL grading whenever the effect is active
      // Default params (sat=1, slopes=1, offsets=0, powers=1) produce identity transform = no visual change
      // This ensures the grading pipeline activates correctly when ASC CDL is applied
      r.asccdlEnabled = e.enabled ? 1 : 0;
      
      // Neutralize lumetri saturation (r.sat) so it doesn't desaturate
      // when ASC CDL is applied without Lumetri - lumetri sat runs BEFORE ASC CDL
      r.sat = 100;
      
      // Use explicit defaults - if ANY param is 0 or undefined, use safe default
      r.asccdlSlopeR = (p.slopeR !== undefined && p.slopeR !== 0) ? (p.slopeR as number) : 1.0;
      r.asccdlSlopeG = (p.slopeG !== undefined && p.slopeG !== 0) ? (p.slopeG as number) : 1.0;
      r.asccdlSlopeB = (p.slopeB !== undefined && p.slopeB !== 0) ? (p.slopeB as number) : 1.0;
      r.asccdlOffsetR = (p.offsetR as number | null | undefined) ?? 0;
      r.asccdlOffsetG = (p.offsetG as number | null | undefined) ?? 0;
      r.asccdlOffsetB = (p.offsetB as number | null | undefined) ?? 0;
      r.asccdlPowerR = (p.powerR !== undefined && p.powerR !== 0) ? (p.powerR as number) : 1.0;
      r.asccdlPowerG = (p.powerG !== undefined && p.powerG !== 0) ? (p.powerG as number) : 1.0;
      r.asccdlPowerB = (p.powerB !== undefined && p.powerB !== 0) ? (p.powerB as number) : 1.0;
      
      // Saturation: ensure minimum of 0.01 to prevent complete desaturation
      r.asccdlSaturation = (p.saturation !== undefined && p.saturation !== null) 
        ? Math.max(p.saturation as number, 0.01) 
        : 1.0;
      
      // Compile ASC CDL masks. `effectMasks` is canonical; `cdlMasks` is the
      // legacy key kept as a fallback for pre-migration projects.
      const cdlMasks = ((p.effectMasks ?? p.cdlMasks) as { masks: any[]; activeMaskId: string | null } | undefined);
      if (cdlMasks?.masks?.length) {
        r.asccdlMaskCount = cdlMasks.masks.length;
        r.asccdlMaskEnabled = [];
        r.asccdlMaskType = [];
        r.asccdlMaskCenterX = [];
        r.asccdlMaskCenterY = [];
        r.asccdlMaskRadiusX = [];
        r.asccdlMaskRadiusY = [];
        r.asccdlMaskWidth = [];
        r.asccdlMaskHeight = [];
        r.asccdlMaskFeather = [];
        r.asccdlMaskOpacity = [];
        r.asccdlMaskExpansion = [];
        r.asccdlMaskInverted = [];
        r.asccdlMaskPoints = [];
        
        for (const m of cdlMasks.masks) {
          r.asccdlMaskEnabled.push(m.enabled !== false);
          r.asccdlMaskType.push(m.type || "rectangle");
          r.asccdlMaskCenterX.push(m.centerX ?? 50);
          r.asccdlMaskCenterY.push(m.centerY ?? 50);
          r.asccdlMaskRadiusX.push(m.radiusX ?? 25);
          r.asccdlMaskRadiusY.push(m.radiusY ?? 25);
          r.asccdlMaskWidth.push(m.width ?? 50);
          r.asccdlMaskHeight.push(m.height ?? 50);
          r.asccdlMaskFeather.push(m.feather ?? 0);
          r.asccdlMaskOpacity.push(m.opacity ?? 100);
          r.asccdlMaskExpansion.push(m.expansion ?? 0);
          r.asccdlMaskInverted.push(m.inverted ?? false);
          r.asccdlMaskPoints.push(m.points || []);
        }
      } else {
        r.asccdlMaskCount = 0;
      }
    } else if (e.kind === "brightness") {
      r.brightness = ((p.brightness as number | null | undefined) ?? 100) / 100;
    } else if (e.kind === "contrast") {
      r.contrast = ((p.contrast as number | null | undefined) ?? 100) / 100;
    } else if (e.kind === "saturation") {
      r.saturation = ((p.saturation as number | null | undefined) ?? 100) / 100;
    } else if (e.kind === "color-balance") {
      // Color Balance (RGB) - three-way color balance with shadows/midtones/highlights
      // Slider range: -100 to +100, normalized to -1.0 to +1.0
      const COLOR_BALANCE_SCALE = 1.0;
      r.colorBalanceShadowR = ((p.shadowRed as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceShadowG = ((p.shadowGreen as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceShadowB = ((p.shadowBlue as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceMidtoneR = ((p.midtoneRed as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceMidtoneG = ((p.midtoneGreen as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceMidtoneB = ((p.midtoneBlue as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceHighlightR = ((p.highlightRed as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceHighlightG = ((p.highlightGreen as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceHighlightB = ((p.highlightBlue as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalancePreserveLuma = p.preserveLuminosity !== false;
      // View mode: 0=color, 1=monochrome, 2=highContrast
      const viewModeMap: Record<string, number> = { color: 0, monochrome: 1, highContrast: 2 };
      r.colorBalanceViewMode = viewModeMap[p.viewMode as string] ?? 0;
      // High Contrast settings
      r.highContrastThreshold = ((p.highContrastThreshold as number | null | undefined) ?? 50);
      r.highContrastSoftness = ((p.highContrastSoftness as number | null | undefined) ?? 20);
    } else if (e.kind === "tint") {
      // Tint: luminance-driven two-color interpolation
      const mapBlack = (p.mapBlack as string) ?? "#000000";
      const mapWhite = (p.mapWhite as string) ?? "#ffffff";
      const amount = ((p.tintAmount as number) ?? 100) / 100;
      // Parse hex to normalized RGB (0..1)
      const parseHex = (hex: string) => {
        const h = hex.replace("#", "");
        return [
          parseInt(h.slice(0, 2), 16) / 255,
          parseInt(h.slice(2, 4), 16) / 255,
          parseInt(h.slice(4, 6), 16) / 255,
        ];
      };
      r.tintEnabled = 1;
      r.tintBlack = parseHex(mapBlack);
      r.tintWhite = parseHex(mapWhite);
      r.tintAmount = Math.max(0, Math.min(1, amount));
    } else if (e.kind === "extract") {
      // Extract: luminance-threshold masking
      r.extractEnabled = 1;
      r.extractBlack = (p.blackInput as number) ?? 0;
      r.extractWhite = (p.whiteInput as number) ?? 255;
      r.extractSoftness = (p.softness as number) ?? 0;
      r.extractInvert = (p.invert as boolean) ? 1 : 0;
    } else if (e.kind === "sharpen") {
      // Standalone Sharpen: Laplacian kernel
      r.standaloneSharpenEnabled = 1;
      r.standaloneSharpenAmount = Math.max(0, Math.min(100, (p.sharpenAmount as number) ?? 0));
    } else if (e.kind === "camera-blur") {
      r.cameraBlurEnabled = 1;
      r.cameraBlurPercent = Math.max(0, Math.min(100, (p.blurPercent as number) ?? 0));
    } else if (e.kind === "gaussian-blur") {
      r.gaussianBlurEnabled = 1;
      r.gaussianBlurRadius = Math.max(0, Math.min(100, (p.bluriness as number) ?? 0));
      // Map dimensions: "both" -> 0, "horizontal" -> 1, "vertical" -> 2
      const dims = (p.dimensions as string) ?? "both";
      r.gaussianBlurDimensions = dims === "horizontal" ? 1 : dims === "vertical" ? 2 : 0;
      // Repeat edge pixels: clamp UV to [0,1] when enabled
      r.gaussianBlurRepeatEdge = (p.repeatEdgePixels as boolean) !== false ? 1 : 0;
      console.log("[GaussianBlur] params:", { bluriness: p.bluriness, dimensions: dims, repeatEdgePixels: p.repeatEdgePixels, uniforms: { radius: r.gaussianBlurRadius, dims: r.gaussianBlurDimensions, repeat: r.gaussianBlurRepeatEdge } });
    } else if (e.kind === "directional-blur") {
      r.directionalBlurEnabled = 1;
      r.directionalBlurAngle = (p.angle as number) ?? 0;
      r.directionalBlurLength = Math.max(0, Math.min(200, (p.blurLength as number) ?? 10));
    } else if (e.kind === "reduce-interlace-flicker") {
      r.reduceFlickerEnabled = 1;
      r.reduceFlickerSoftness = Math.max(0, Math.min(100, (p.softness as number) ?? 0));
    } else if (e.kind === "unsharp-mask") {
      r.unsharpMaskEnabled = 1;
      r.unsharpMaskAmount = Math.max(0, Math.min(500, (p.amount as number) ?? 0));
      r.unsharpMaskRadius = Math.max(0.1, Math.min(500, (p.radius as number) ?? 1.0));
      r.unsharpMaskThreshold = Math.max(0, Math.min(255, (p.threshold as number) ?? 0));
    } else if (e.kind === "lighting-effects") {
      r.lightingEnabled = 1;
      r.lightingIntensity = Math.max(0, Math.min(300, (p.intensity as number) ?? 100));
      r.lightingAmbient = Math.max(0, Math.min(100, (p.ambientLight as number) ?? 30));
      const lightType = (p.lightType as string) ?? "spot";
      r.lightingType = lightType === "directional" ? 1 : lightType === "omni" ? 2 : 0;
      // Light color arrives as a hex string ("#rrggbb").
      const lightHex = String((p.lightColor as string) ?? "#ffffff").replace("#", "");
      if (/^[0-9a-fA-F]{6}$/.test(lightHex)) {
        r.lightingColorR = parseInt(lightHex.slice(0, 2), 16) / 255;
        r.lightingColorG = parseInt(lightHex.slice(2, 4), 16) / 255;
        r.lightingColorB = parseInt(lightHex.slice(4, 6), 16) / 255;
      }
  }

  return r;
}

/** Per-instance pass list in authored stack order. This is what the render
 *  loop consumes: one entry -> one full-screen pass. */
export function getEffectPasses(
  effects: GpuVideoWrapperProps["effects"],
): EffectPassUniforms[] {
  if (!effects?.length) return [];
  const passes: EffectPassUniforms[] = [];
  for (const e of effects) {
    if (!e.enabled) continue;
    if (!GPU_EFFECT_KINDS.has(e.kind)) continue;
    passes.push(getOneEffectUniforms(e));
  }
  return passes;
}

function getEffectUniforms(
  effects: GpuVideoWrapperProps["effects"],
  globalGrading?: GpuVideoWrapperProps["globalGrading"]
) {
  const r = makeBaseEffectUniforms();
  // The per-instance passes travel alongside the frame-global uniforms; the
  // render loop applies each pass in order. See getEffectPasses.
  const passes = getEffectPasses(effects);

  // Global grading uniforms
  if (globalGrading?.enabled) {
    const p = globalGrading.params || {};
    const wb = (p as any).whiteBalance || {};
    const light = (p as any).light || {};
    const wheels = (p as any).colorWheelsAndMatch || {};
    const vig = (p as any).vignette || {};
    const adj = (p as any).adjustments || {};
    const tint = (p as any).tint || {};
    const shadowTint = tint.shadowTint || {};
    const highlightTint = tint.highlightTint || {};
    const rgbCurves = (p as any).rgbCurves || {};
    const key = (p as any).key || {};
    const hsl = key.hsl || {};
    const correction = (p as any).correction || {};
    const correctionColor = correction.color || {};

    r.globalEnabled = 1;
    r.globalTemperature = wb.temperature ?? 0;
    r.globalTint = wb.tint ?? 0;
    r.globalSaturation = (wb.saturation ?? 100) / 100;
    r.globalExposure = light.exposure ?? 0;
    r.globalContrast = (light.contrast ?? 0) / 100;
    r.globalHighlights = (light.highlights ?? 0) / 100;
    r.globalShadows = (light.shadows ?? 0) / 100;
    r.globalWhites = (light.whites ?? 0) / 100;
    r.globalBlacks = (light.blacks ?? 0) / 100;
    r.globalShadowsR = wheels.shadows?.r ?? 0;
    r.globalShadowsG = wheels.shadows?.g ?? 0;
    r.globalShadowsB = wheels.shadows?.b ?? 0;
    r.globalMidtonesR = wheels.midtones?.r ?? 0;
    r.globalMidtonesG = wheels.midtones?.g ?? 0;
    r.globalMidtonesB = wheels.midtones?.b ?? 0;
    r.globalHighlightsR = wheels.highlights?.r ?? 0;
    r.globalHighlightsG = wheels.highlights?.g ?? 0;
    r.globalHighlightsB = wheels.highlights?.b ?? 0;
    r.globalVigAmount = vig.amount ?? 0;
    r.globalVigMidpoint = vig.midpoint ?? 50;
    r.globalVigRoundness = vig.roundness ?? 0;
    r.globalVigFeather = vig.feather ?? 50;
    r.globalVigInvert = vig.invert ? 1 : 0;

    // Creative
    r.globalCreativeSaturation = adj.saturation ?? 100;
    r.globalVibrance = adj.vibrance ?? 0;
    r.globalFadedFilm = adj.fadedFilm ?? 0;
    r.globalSharpen = adj.sharpen ?? 0;
    r.globalShadowTintR = shadowTint.r ?? 0;
    r.globalShadowTintG = shadowTint.g ?? 0;
    r.globalShadowTintB = shadowTint.b ?? 0;
    r.globalHighlightTintR = highlightTint.r ?? 0;
    r.globalHighlightTintG = highlightTint.g ?? 0;
    r.globalHighlightTintB = highlightTint.b ?? 0;
    r.globalTintBalance = tint.balance ?? 0;

    // RGB Curves (convert point arrays to scalar strength)
    const getCurveScalar = (points: unknown): number => {
      if (!Array.isArray(points) || points.length < 2) return 0;
      let sumOffset = 0;
      for (const pt of points) {
        if (typeof pt === "object" && pt && "x" in pt && "y" in pt) {
          sumOffset += ((pt as {x: number; y: number}).y - (pt as {x: number; y: number}).x);
        }
      }
      return (-sumOffset / points.length) * 0.8;
    };
    r.globalRgbCurveMaster = getCurveScalar(rgbCurves.master);
    r.globalRgbCurveRed = getCurveScalar(rgbCurves.red);
    r.globalRgbCurveGreen = getCurveScalar(rgbCurves.green);
    r.globalRgbCurveBlue = getCurveScalar(rgbCurves.blue);

    // HSL Secondary
    r.globalHslH = hsl.h ?? 0;
    r.globalHslS = hsl.s ?? 50;
    r.globalHslL = hsl.l ?? 50;
    r.globalCorrectionR = correctionColor.r ?? 0;
    r.globalCorrectionG = correctionColor.g ?? 0;
    r.globalCorrectionB = correctionColor.b ?? 0;
    r.globalCorrectionTemp = correction.temperature ?? 0;
    r.globalCorrectionTint = correction.tint ?? 0;
    r.globalCorrectionContrast = correction.contrast ?? 0;
    r.globalCorrectionSat = correction.saturation ?? 0;
  }

  return { ...r, passes, effectCount: passes.length };
}

// ============================================
// MULTI-PASS EFFECT CHAIN HELPERS
// ============================================

/** Shader `u_passKind` values. MUST stay in sync with the GLSL comment block
 *  above `uniform float u_passKind;` and with `PASS_KIND_NAMES` below. */
const PASS_KIND: Record<string, number> = {
  "lumetri-color": 0,
  "asc-cdl": 1,
  "brightness": 2,
  "contrast": 3,
  "saturation": 4,
  "gaussian-blur": 5,
  "reduce-interlace-flicker": 6,
  "unsharp-mask": 7,
  "color-balance": 8,
  "tint": 9,
  "extract": 10,
  "sharpen": 11,
  "camera-blur": 12,
  "directional-blur": 13,
  "lighting-effects": 14,
};

/** Compile-time gate for the per-kind effect program. Each effect kind is built
 *  into its own WebGL program with exactly one arm active (via `#ifdef
 *  EFFECT_<NAME>` in the fragment shader). This avoids the D3D11/ANGLE link
 *  failure that the old single mega-program hit: a program containing all 15
 *  dynamic `if (kX …)` arms exceeded the translator's complexity budget and
 *  failed to link with an empty info log, non-deterministically. */
const EFFECT_DEFINE: Record<string, string> = {
  "lumetri-color": "#define EFFECT_LUMETRI\n",
  "asc-cdl": "#define EFFECT_ASCCDL\n",
  "brightness": "#define EFFECT_BRIGHTNESS\n",
  "contrast": "#define EFFECT_CONTRAST\n",
  "saturation": "#define EFFECT_SATURATION\n",
  "color-balance": "#define EFFECT_COLORBAL\n",
  "tint": "#define EFFECT_TINT\n",
  "extract": "#define EFFECT_EXTRACT\n",
  "sharpen": "#define EFFECT_SHARPEN\n",
  "camera-blur": "#define EFFECT_CAMBLUR\n",
  "gaussian-blur": "#define EFFECT_GAUSSIAN\n",
  "directional-blur": "#define EFFECT_DIRBLUR\n",
  "reduce-interlace-flicker": "#define EFFECT_REDUCEFLK\n",
  "unsharp-mask": "#define EFFECT_UNSHARP\n",
  "lighting-effects": "#define EFFECT_LIGHTING\n",
};

export function passKindIndex(kind: string): number {
  return PASS_KIND[kind] ?? -1;
}

/**
 * The vertical-flip decision for a given effect-chain pass.
 *
 * The flip compensates the DOM-source upload ONLY. The DOM video is uploaded
 * with `UNPACK_FLIP_Y_WEBGL` at its default (false), so its top row lands at
 * texture `v = 0`; a ping-pong FBO, by contrast, is written through this same
 * vertex shader, so its rows are already stored pre-flipped and need no further
 * correction. Pass 0 is the only pass that samples the raw DOM source (every
 * later pass samples a chain target), so the flip must be `1` exactly there and
 * `0` everywhere else.
 *
 * Baking the flip as a constant applied every pass made orientation alternate
 * with the effect count — one effect looked right, adding a second turned the
 * clip upside down, a third turned it back. This helper is the single source
 * of truth for that decision so the contract is unit-testable
 * (`effect-chain-flip-parity.test.ts`) without a GL context.
 */
export function flipYForPass(passIndex: number): 0 | 1 {
  return passIndex === 0 ? 1 : 0;
}

/**
 * Flip decision keyed on EXECUTED passes, not loop iterations.
 *
 * The render loop below skips passes whose program failed to build. The old
 * code keyed the flip (and the ping-pong advance) on the loop index `i`,
 * so a skipped pass shifted parity for every later pass AND advanced the
 * ping-pong targets onto an unwritten framebuffer — the next pass then
 * sampled garbage with the wrong orientation. With 2+ effects this reads
 * exactly as "adding effect N flips the video".
 *
 * `executedIndex` counts only passes that actually drew (pass 0 samples the
 * DOM source and owns the one flip; every later executed pass samples a
 * chain FBO and must not re-flip). Equivalent to `flipYForPass` when no
 * pass is skipped, and testable without a GL context.
 */
export function flipYForExecutedPass(executedIndex: number): 0 | 1 {
  return executedIndex === 0 ? 1 : 0;
}

type ChainTarget = { framebuffer: WebGLFramebuffer; texture: WebGLTexture };

/** Reusable ping-pong render targets for the effect chain.
 *
 *  Allocated once per (context, size) and reused every frame — a multi-pass
 *  chain must NOT allocate a texture per pass per frame, which is the obvious
 *  way to make duplicate effects expensive (fix 5b). Keyed on the context so a
 *  re-init (which creates a new context) discards stale handles. */
const chainTargetCacheRef: { current: { gl: WebGLRenderingContext | null; size: string; targets: ChainTarget[] } } =
  { current: { gl: null, size: "", targets: [] } };

function getChainTargets(
  gl: WebGLRenderingContext,
  width: number,
  height: number,
  count: number,
): ChainTarget[] {
  const cache = chainTargetCacheRef.current;
  const size = `${width}x${height}`;
  if (cache.gl !== gl || cache.size !== size || cache.targets.length < count) {
    // Drop the previous generation (different context or canvas size).
    for (const t of cache.targets) {
      gl.deleteFramebuffer(t.framebuffer);
      gl.deleteTexture(t.texture);
    }
    const targets: ChainTarget[] = [];
    for (let i = 0; i < count; i++) {
      const texture = gl.createTexture();
      if (!texture) throw new Error("effect chain: could not allocate render target texture");
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      const framebuffer = gl.createFramebuffer();
      if (!framebuffer) throw new Error("effect chain: could not allocate render target framebuffer");
      gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      const status = gl.checkFramebufferStatus(gl.FRAMEBUFFER);
      if (status !== gl.FRAMEBUFFER_COMPLETE) {
        throw new Error(`effect chain: render target incomplete (0x${status.toString(16)})`);
      }
      targets.push({ framebuffer, texture });
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    cache.gl = gl;
    cache.size = size;
    cache.targets = targets;
  }
  return cache.targets;
}

/** Upload one effect instance's own uniforms for its pass.
 *
 *  Every value here comes from THAT instance's `EffectPassUniforms`, which was
 *  built from that instance's params alone. Nothing is inherited from a sibling
 *  instance, which is what makes "change instance N" affect only instance N. */
function uploadEffectPassUniforms(
  gl: WebGLRenderingContext,
  loc: (name: string) => WebGLUniformLocation | null,
  p: EffectPassUniforms,
): void {
  const f = (name: string, v: number) => gl.uniform1f(loc(name), v);
  const i = (name: string, v: number) => gl.uniform1i(loc(name), v);

  // Standalone factors (always uploaded: a non-matching arm simply never reads them)
  f("u_brightness", p.brightness);
  f("u_contrast", p.contrast);
  f("u_saturation", p.saturation);

  // Lumetri
  f("u_inputLut", p.inputLut);
  f("u_lumetriTemperature", p.temp);
  f("u_lumetriTint", p.tint);
  f("u_lumetriSaturation", p.sat);
  f("u_lumetriExposure", p.exp);
  f("u_lumetriContrast", p.con);
  f("u_lumetriHighlights", p.high);
  f("u_lumetriShadows", p.shadow);
  f("u_lumetriWhites", p.white);
  f("u_lumetriBlacks", p.black);
  f("u_shadowsR", p.shadowsR); f("u_shadowsG", p.shadowsG); f("u_shadowsB", p.shadowsB);
  f("u_midtonesR", p.midtonesR); f("u_midtonesG", p.midtonesG); f("u_midtonesB", p.midtonesB);
  f("u_highlightsR", p.highlightsR); f("u_highlightsG", p.highlightsG); f("u_highlightsB", p.highlightsB);
  f("u_shadowTintR", p.shadowTintR); f("u_shadowTintG", p.shadowTintG); f("u_shadowTintB", p.shadowTintB);
  f("u_highlightTintR", p.highlightTintR); f("u_highlightTintG", p.highlightTintG); f("u_highlightTintB", p.highlightTintB);
  f("u_tintBalance", p.tintBalance);
  f("u_vibrance", p.vibrance);
  f("u_sharpen", p.sharpen);
  f("u_fadedFilm", p.fadedFilm);
  f("u_creativeSaturation", p.creativeSaturation);

  // RGB curves
  const rc = p.rgbCurveCounts || [0, 0, 0, 0];
  gl.uniform4f(loc("u_rgbCurveCounts"), rc[0] || 0, rc[1] || 0, rc[2] || 0, rc[3] || 0);
  const rcPts = p.rgbCurvePts || [[], [], [], []];
  for (let ch = 0; ch < 4; ch++) {
    const pts = rcPts[ch] || [];
    for (let k = 0; k < 4; k++) {
      const p0 = pts[k * 2] || { x: 0, y: 0 };
      const p1 = pts[k * 2 + 1] || { x: 0, y: 0 };
      gl.uniform4f(loc(`u_rgbCurvePts[${ch * 4 + k}]`), p0.x, p0.y, p1.x, p1.y);
    }
  }

  // Hue/sat curves
  const curvePoints = p.hueSatCurvePoints || [[], [], [], [], []];
  const curveNames = ["u_hueVsSat", "u_hueVsHue", "u_hueVsLuma", "u_lumaVsSat", "u_satVsSat"];
  const curveCountNames = ["u_hueVsSatCount", "u_hueVsHueCount", "u_hueVsLumaCount", "u_lumaVsSatCount", "u_satVsSatCount"];
  for (let c = 0; c < 5; c++) {
    const pts = curvePoints[c] || [];
    i(curveCountNames[c], pts.length);
    for (let k = 0; k < 10; k++) {
      if (k < pts.length) {
        gl.uniform3f(loc(`${curveNames[c]}Points[${k}]`), pts[k].x, pts[k].y, 0);
      } else {
        gl.uniform3f(loc(`${curveNames[c]}Points[${k}]`), 0, 0, 0);
      }
    }
  }
  i("u_hueSatCurvesActive", p.hueSatCurvesActive || 0);
  i("u_hueVsLumaActive", p.hueVsLumaActive || 0);

  // HSL Secondary
  f("u_hslEnabled", p.hslEnabled);
  f("u_hslHueMin", p.hslHueMin); f("u_hslHueMax", p.hslHueMax);
  f("u_hslSatMin", p.hslSatMin); f("u_hslSatMax", p.hslSatMax);
  f("u_hslLumMin", p.hslLumMin); f("u_hslLumMax", p.hslLumMax);
  f("u_hslColorR", p.hslColorR); f("u_hslColorG", p.hslColorG); f("u_hslColorB", p.hslColorB);
  f("u_hslSaturation", p.hslSaturation); f("u_hslContrast", p.hslContrast);
  f("u_hslTemperature", p.hslTemperature); f("u_hslTint", p.hslTint);
  f("u_hslSharpen", p.hslSharpen); f("u_hslShowMask", p.hslShowMask);
  f("u_hslColorOrGray", p.hslColorOrGray);
  gl.uniform3f(loc("u_hslKeyColor"), p.hslKeyColorR, p.hslKeyColorG, p.hslKeyColorB);
  f("u_hslInvert", p.hslInvert); f("u_hslShowMaskOpacity", p.hslShowMaskOpacity);
  f("u_hslDenoise", p.hslDenoise); f("u_hslBlur", p.hslBlur);
  f("u_hslFeather", p.hslFeather);

  // Vignette
  f("u_vignetteEnabled", p.vignetteEnabled);
  f("u_vignetteAmount", p.vignetteAmount);
  f("u_vignetteMidpoint", p.vignetteMidpoint);
  f("u_vignetteRoundness", p.vignetteRoundness);
  f("u_vignetteFeather", p.vignetteFeather);
  f("u_vignetteInvert", p.vignetteInvert ? 1.0 : 0.0);

  // ASC CDL
  f("u_asccdlEnabled", p.asccdlEnabled ? 1.0 : 0.0);
  f("u_asccdlSlopeR", p.asccdlSlopeR); f("u_asccdlSlopeG", p.asccdlSlopeG); f("u_asccdlSlopeB", p.asccdlSlopeB);
  f("u_asccdlOffsetR", p.asccdlOffsetR); f("u_asccdlOffsetG", p.asccdlOffsetG); f("u_asccdlOffsetB", p.asccdlOffsetB);
  f("u_asccdlPowerR", p.asccdlPowerR); f("u_asccdlPowerG", p.asccdlPowerG); f("u_asccdlPowerB", p.asccdlPowerB);
  f("u_asccdlSaturation", p.asccdlSaturation);
  i("u_asccdlMaskCount", p.asccdlMaskCount);
  for (let k = 0; k < 8; k++) {
    f(`u_asccdlMaskEnabled[${k}]`, p.asccdlMaskEnabled[k] ? 1.0 : 0.0);
    const mt = p.asccdlMaskType[k];
    f(`u_asccdlMaskType[${k}]`, mt === "oval" ? 1 : mt === "polygon" ? 2 : 0);
    f(`u_asccdlMaskCenterX[${k}]`, p.asccdlMaskCenterX[k] ?? 50);
    f(`u_asccdlMaskCenterY[${k}]`, p.asccdlMaskCenterY[k] ?? 50);
    f(`u_asccdlMaskRadiusX[${k}]`, p.asccdlMaskRadiusX[k] ?? 25);
    f(`u_asccdlMaskRadiusY[${k}]`, p.asccdlMaskRadiusY[k] ?? 25);
    f(`u_asccdlMaskWidth[${k}]`, p.asccdlMaskWidth[k] ?? 50);
    f(`u_asccdlMaskHeight[${k}]`, p.asccdlMaskHeight[k] ?? 50);
    f(`u_asccdlMaskFeather[${k}]`, p.asccdlMaskFeather[k] ?? 0);
    f(`u_asccdlMaskOpacity[${k}]`, p.asccdlMaskOpacity[k] ?? 100);
    f(`u_asccdlMaskExpansion[${k}]`, p.asccdlMaskExpansion[k] ?? 0);
    f(`u_asccdlMaskInverted[${k}]`, p.asccdlMaskInverted[k] ? 1.0 : 0.0);
  }

  // Color balance
  f("u_colorBalanceShadowR", p.colorBalanceShadowR); f("u_colorBalanceShadowG", p.colorBalanceShadowG); f("u_colorBalanceShadowB", p.colorBalanceShadowB);
  f("u_colorBalanceMidtoneR", p.colorBalanceMidtoneR); f("u_colorBalanceMidtoneG", p.colorBalanceMidtoneG); f("u_colorBalanceMidtoneB", p.colorBalanceMidtoneB);
  f("u_colorBalanceHighlightR", p.colorBalanceHighlightR); f("u_colorBalanceHighlightG", p.colorBalanceHighlightG); f("u_colorBalanceHighlightB", p.colorBalanceHighlightB);
  f("u_colorBalancePreserveLuma", p.colorBalancePreserveLuma ? 1.0 : 0.0);
  i("u_colorBalanceViewMode", p.colorBalanceViewMode);
  f("u_highContrastThreshold", p.highContrastThreshold);
  f("u_highContrastSoftness", p.highContrastSoftness);

  // Tint / extract / blurs / masks / lighting
  f("u_tintEnabled", p.tintEnabled);
  gl.uniform3fv(loc("u_tintBlack"), p.tintBlack);
  gl.uniform3fv(loc("u_tintWhite"), p.tintWhite);
  f("u_tintAmount", p.tintAmount);
  f("u_extractEnabled", p.extractEnabled);
  f("u_extractBlack", p.extractBlack); f("u_extractWhite", p.extractWhite);
  f("u_extractSoftness", p.extractSoftness); f("u_extractInvert", p.extractInvert);
  f("u_cameraBlurEnabled", p.cameraBlurEnabled); f("u_cameraBlurPercent", p.cameraBlurPercent);
  f("u_gaussianBlurEnabled", p.gaussianBlurEnabled); f("u_gaussianBlurRadius", p.gaussianBlurRadius);
  f("u_gaussianBlurDimensions", p.gaussianBlurDimensions); f("u_gaussianBlurRepeatEdge", p.gaussianBlurRepeatEdge);
  f("u_directionalBlurEnabled", p.directionalBlurEnabled); f("u_directionalBlurAngle", p.directionalBlurAngle);
  f("u_directionalBlurLength", p.directionalBlurLength);
  f("u_reduceFlickerEnabled", p.reduceFlickerEnabled); f("u_reduceFlickerSoftness", p.reduceFlickerSoftness);
  f("u_unsharpMaskEnabled", p.unsharpMaskEnabled); f("u_unsharpMaskAmount", p.unsharpMaskAmount);
  f("u_unsharpMaskRadius", p.unsharpMaskRadius); f("u_unsharpMaskThreshold", p.unsharpMaskThreshold);
  f("u_standaloneSharpenEnabled", p.standaloneSharpenEnabled); f("u_standaloneSharpenAmount", p.standaloneSharpenAmount);
  f("u_lightingEnabled", p.lightingEnabled); f("u_lightingIntensity", p.lightingIntensity);
  f("u_lightingAmbient", p.lightingAmbient); f("u_lightingType", p.lightingType);
  f("u_lightingColorR", p.lightingColorR); f("u_lightingColorG", p.lightingColorG); f("u_lightingColorB", p.lightingColorB);
}

/** Frame-global grading is NOT per-instance: upload it only on the pass that
 *  will apply it (the last one), and switch it off everywhere else. */
function uploadGlobalGradingUniforms(
  gl: WebGLRenderingContext,
  loc: (name: string) => WebGLUniformLocation | null,
  u: ReturnType<typeof getEffectUniforms>,
  enabled: boolean,
): void {
  const f = (name: string, v: number) => gl.uniform1f(loc(name), enabled ? v : (name === "u_globalSaturation" ? 1 : name === "u_globalCreativeSaturation" ? 100 : 0));
  gl.uniform1f(loc("u_globalEnabled"), enabled && u.globalEnabled ? 1 : 0);
  f("u_globalTemperature", u.globalTemperature); f("u_globalTint", u.globalTint);
  f("u_globalSaturation", u.globalSaturation);
  f("u_globalExposure", u.globalExposure); f("u_globalContrast", u.globalContrast);
  f("u_globalHighlights", u.globalHighlights); f("u_globalShadows", u.globalShadows);
  f("u_globalWhites", u.globalWhites); f("u_globalBlacks", u.globalBlacks);
  f("u_globalShadowsR", u.globalShadowsR); f("u_globalShadowsG", u.globalShadowsG); f("u_globalShadowsB", u.globalShadowsB);
  f("u_globalMidtonesR", u.globalMidtonesR); f("u_globalMidtonesG", u.globalMidtonesG); f("u_globalMidtonesB", u.globalMidtonesB);
  f("u_globalHighlightsR", u.globalHighlightsR); f("u_globalHighlightsG", u.globalHighlightsG); f("u_globalHighlightsB", u.globalHighlightsB);
  f("u_globalVigAmount", u.globalVigAmount); f("u_globalVigMidpoint", u.globalVigMidpoint);
  f("u_globalVigRoundness", u.globalVigRoundness); f("u_globalVigFeather", u.globalVigFeather);
  f("u_globalVigInvert", u.globalVigInvert);
  f("u_globalCreativeSaturation", u.globalCreativeSaturation);
  f("u_globalVibrance", u.globalVibrance); f("u_globalFadedFilm", u.globalFadedFilm);
  f("u_globalSharpen", u.globalSharpen);
  f("u_globalShadowTintR", u.globalShadowTintR); f("u_globalShadowTintG", u.globalShadowTintG); f("u_globalShadowTintB", u.globalShadowTintB);
  f("u_globalHighlightTintR", u.globalHighlightTintR); f("u_globalHighlightTintG", u.globalHighlightTintG); f("u_globalHighlightTintB", u.globalHighlightTintB);
  f("u_globalTintBalance", u.globalTintBalance);
  f("u_globalRgbCurveMaster", u.globalRgbCurveMaster); f("u_globalRgbCurveRed", u.globalRgbCurveRed);
  f("u_globalRgbCurveGreen", u.globalRgbCurveGreen); f("u_globalRgbCurveBlue", u.globalRgbCurveBlue);
  f("u_globalHslH", u.globalHslH); f("u_globalHslS", u.globalHslS); f("u_globalHslL", u.globalHslL);
  f("u_globalCorrectionR", u.globalCorrectionR); f("u_globalCorrectionG", u.globalCorrectionG); f("u_globalCorrectionB", u.globalCorrectionB);
  f("u_globalCorrectionTemp", u.globalCorrectionTemp); f("u_globalCorrectionTint", u.globalCorrectionTint);
  f("u_globalCorrectionContrast", u.globalCorrectionContrast); f("u_globalCorrectionSat", u.globalCorrectionSat);
}

// ============================================
// MAIN COMPONENT
// ============================================
export function GpuVideoWrapper({
  children, width, height, effects = [], className, cssFilter, globalGrading, maskStyle
}: GpuVideoWrapperProps) {

  const hasGpu = useMemo(() =>
    globalGrading?.enabled ||
    effects?.some(e => e.enabled &&
      ["lumetri-color", "asc-cdl", "brightness", "contrast", "saturation", "color-balance", "tint", "extract", "sharpen", "camera-blur", "gaussian-blur", "directional-blur", "reduce-interlace-flicker", "unsharp-mask", "lighting-effects"].includes(e.kind)),
    [effects, globalGrading]
  );

  const uniforms = useMemo(() => getEffectUniforms(effects, globalGrading), [effects, globalGrading]);
  const combinedCssFilter = useMemo(() => 
    cssFilter || buildCssFilter(effects), [effects, cssFilter]);
  
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const glRef = useRef<WebGLRenderingContext | null>(null);
  const programCacheRef = useRef<Map<string, { program: WebGLProgram; locCache: Map<string, WebGLUniformLocation | null> }>>(new Map());
  const vsRef = useRef<WebGLShader | null>(null);
  const vboRef = useRef<WebGLBuffer | null>(null);
  const texRef = useRef<WebGLTexture | null>(null);
  const posLocRef = useRef<GLint>(-1);
  const texLocRef = useRef<GLint>(-1);
  const animationRef = useRef<number | null>(null);
  const uniformsRef = useRef(uniforms);
  const uniformsDirtyRef = useRef(true);
  // Chunk 2: adaptive resolution — hysteresis + cooldown, preview only (never export)
  const adaptiveControllerRef = useRef(getAdaptiveResolutionController());
  const lastAdaptiveCheckRef = useRef(0);
  const lastTierRef = useRef<string>("full");
  // Chunk 3: render-loop hygiene — tex allocation tracking, paused skip, uniform cache
  const lastVideoTimeRef = useRef<number>(-1);
  const texAllocatedRef = useRef(false);
  const texAllocatedSizeRef = useRef<{ w: number; h: number } | null>(null);
  const preserveBufferRef = useRef<boolean>( (() => {
    try {
      const v = (typeof window !== "undefined" ? window.localStorage?.getItem("GPU_PRESERVE_BUFFER") : null);
      if (v === "1") return true;
      if (v === "0") return false;
    } catch {}
    return false; // Chunk 3: default false (test & remove with fallback per Decision 3)
  })() );

  // Mark uniforms dirty when they change (new reference from useMemo).
  if (uniforms !== uniformsRef.current) {
    uniformsDirtyRef.current = true;
    uniformsRef.current = uniforms;
  }

  const [webglReady, setWebglReady] = useState(false);
  const [firstFrameRendered, setFirstFrameRendered] = useState(false);
  const [initError, setInitError] = useState<string | null>(null);
  
  // Initialize WebGL — Chunk 0 instrumented (timing only, zero behavior change)
  const initWebGL = useCallback(() => {
    if (!canvasRef.current) return;

    const _gpuWrapperInitT0 = performance.now();
    let _getContextMs = 0;
    let _vsCompileMs = 0;

    const canvas = canvasRef.current;
    const _getContextT0 = performance.now();
    const gl = canvas.getContext("webgl", { preserveDrawingBuffer: preserveBufferRef.current } as WebGLContextAttributes);
    _getContextMs = performance.now() - _getContextT0;

    if (!gl) {
      console.error("[GpuVideoWrapper] WebGL not supported");
      setInitError("WebGL not supported");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "webgl-not-supported", getContextMs: Number(_getContextMs.toFixed(2)) });
      return;
    }

    // Register context for diagnostic tracking
    webglTracker.registerContext({ gl, canvas, label: "gpu-wrapper" });

    // Compile vertex shader — timed
    const vs = gl.createShader(gl.VERTEX_SHADER)!;
    gl.shaderSource(vs, VERTEX_SHADER);
    const _vsT0 = performance.now();
    gl.compileShader(vs);
    _vsCompileMs = performance.now() - _vsT0;
    const _vsOk = !!gl.getShaderParameter(vs, gl.COMPILE_STATUS);
    if (!_vsOk) {
      console.error("[GpuVideoWrapper] VS error:", gl.getShaderInfoLog(vs));
      setInitError("Vertex shader error");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "vs-compile-fail", vsCompileMs: Number(_vsCompileMs.toFixed(2)), log: gl.getShaderInfoLog(vs)?.slice(0, 500) });
      return;
    }
    // Shared vertex shader — reused by every per-kind program (a shader object can
    // be attached to multiple programs).
    vsRef.current = vs;

    // Compile fragment shader — timed (mega-shader ~2,370 lines — the stall)
    // The fragment shader is NOT compiled here as a single mega-program. Doing so
    // made the D3D11/ANGLE translator exceed its linker budget and the program
    // failed to link with an empty info log (the user-visible
    // "[GpuVideoWrapper] Program error: \"\""). It is split into one program per
    // effect kind at build time (see getOrBuildProgram below), each carrying the
    // common pipeline plus a single arm. The vertex shader compiled above is
    // shared by every variant.

    webglTracker.trackCreate("shaders", "gpu-wrapper");

    // ── Chunk 0: emit init timing (answers Q1-Q3) — zero behavior change ──
    // ── Chunk 0: emit init timing (answers Q1-Q3) — zero behavior change ──
    const _totalInitMs = performance.now() - _gpuWrapperInitT0;
    diagnostics.emit("gpu-wrapper-init-timing", {
      getContextMs: Number(_getContextMs.toFixed(2)),
      vsCompileMs: Number(_vsCompileMs.toFixed(2)),
      vsSourceChars: VERTEX_SHADER.length,
      fsSourceChars: FRAGMENT_SHADER.length,
      totalInitMs: Number(_totalInitMs.toFixed(2)),
      vsStatus: _vsOk,
      timestamp: performance.now(),
    });
    if (_vsCompileMs > 50) {
      diagnostics.emit("gpu-wrapper-init-long", {
        vsCompileMs: Number(_vsCompileMs.toFixed(2)),
        totalInitMs: Number(_totalInitMs.toFixed(2)),
      });
    }
    // Expose last timing for manual inspection / baseline capture
    try { (window as any).__gpuWrapperLastInitTiming = { getContextMs: _getContextMs, vsCompileMs: _vsCompileMs, fsSourceChars: FRAGMENT_SHADER.length, _initWallTime: performance.now() }; } catch {}


    glRef.current = gl;
    uniformsDirtyRef.current = true;
    setWebglReady(true);
    console.log("[GpuVideoWrapper] WebGL initialized!");

    // ============================================
    // Create quad geometry (vertices + texCoords)
    // ============================================
    const vertices = new Float32Array([
      -1, -1,  0, 0,
       1, -1,  1, 0,
      -1,  1,  0, 1,
       1,  1,  1, 1,
    ]);

    const vbo = gl.createBuffer()!;
    webglTracker.trackCreate("buffers", "gpu-wrapper");
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);
    vboRef.current = vbo;

    // Attribute locations are fixed at 0/1 via bindAttribLocation in
    // getOrBuildProgram, so every per-kind program shares this layout.
    posLocRef.current = 0;
    texLocRef.current = 1;

    // Create reusable texture
    const tex = gl.createTexture()!;
    webglTracker.trackCreate("textures", "gpu-wrapper");
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    texRef.current = tex;

    // Per-program uniform locations are cached lazily on first use in the render loop (see getCachedUniform / getOrBuildProgram).
    // Reset tex allocation tracking for new program/canvas
    texAllocatedRef.current = false;
    texAllocatedSizeRef.current = null;
    lastVideoTimeRef.current = -1;
  }, []);

  // Build (and cache) one WebGL program per effect kind. Each variant is the
  // common pipeline + exactly ONE arm (selected at compile time via
  // EFFECT_DEFINE), so no single program carries all 15 dynamic branches — that
  // was what made the single mega-program exceed the D3D11/ANGLE linker budget
  // and fail to link with an empty info log. The vertex shader is shared across
  // all variants.
  const getOrBuildProgram = useCallback((kind: string) => {
    const gl = glRef.current;
    if (!gl) return null;
    const cached = programCacheRef.current.get(kind);
    if (cached) return cached;
    if (!vsRef.current) return null; // initWebGL must have run first
    const def = EFFECT_DEFINE[kind] ?? "";
    const fs = gl.createShader(gl.FRAGMENT_SHADER)!;
    gl.shaderSource(fs, def + FRAGMENT_SHADER);
    gl.compileShader(fs);
    if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
      console.error("[GpuVideoWrapper] FS error:", gl.getShaderInfoLog(fs));
      setInitError("Fragment shader error");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "fs-compile-fail", fsSourceChars: FRAGMENT_SHADER.length, log: gl.getShaderInfoLog(fs)?.slice(0, 500) });
      return null;
    }
    const program = gl.createProgram()!;
    gl.attachShader(program, vsRef.current);
    gl.attachShader(program, fs);
    gl.bindAttribLocation(program, 0, "a_position");
    gl.bindAttribLocation(program, 1, "a_texCoord");
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error("[GpuVideoWrapper] Program error:", gl.getProgramInfoLog(program));
      setInitError("Program link error");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "link-fail", log: gl.getProgramInfoLog(program)?.slice(0, 500) });
      return null;
    }
    const entry = { program, locCache: new Map<string, WebGLUniformLocation | null>() };
    programCacheRef.current.set(kind, entry);
    // Telemetry: this program's uniform-location cache is initialized here.
    // With one program per effect kind this fires once per kind and is then
    // served from `programCacheRef` — never on the per-frame path, which is the
    // invariant the "uniform location cache — init-only" guard protects.
    diagnostics.emit("gpu-wrapper-uniform-cache-init", { kind });
    return entry;
  }, []);

 // Render frame — Chunk 0 instrumented (frame-time distribution, first-draw; zero behavior change)
  const render = useCallback(() => {
    // ── Chunk 0: raf-monitor frame timing (answers cold-start frame-time distribution) ──
    const _rafEnd = rafMonitor.startFrame("gpu-wrapper", DiagLevel.FULL, 16);
    const gl = glRef.current;
    const globalEntry = getOrBuildProgram("global");
    const program = globalEntry ? globalEntry.program : null;
    const canvas = canvasRef.current;
    const container = containerRef.current;
    const vbo = vboRef.current;
    const tex = texRef.current;
    const posLoc = posLocRef.current;
    const texLoc = texLocRef.current;
    const uniforms = uniformsRef.current;

    if (!gl || !program || !canvas || !container || !vbo || !tex || posLoc < 0 || texLoc < 0) {
      _rafEnd();
      animationRef.current = requestAnimationFrame(render);
      return;
    }

    const video = container.querySelector("video") as HTMLVideoElement;

    if (!video || video.readyState < 2) {
      _rafEnd();
      animationRef.current = requestAnimationFrame(render);
      return;
    }

    try {
      const renderStart = performance.now();

      // ── Chunk 2: adaptive resolution (hysteresis + cooldown, kill-switchable, export untouched) ──
      const _now = performance.now();
      if (_now - lastAdaptiveCheckRef.current > 500) {
        lastAdaptiveCheckRef.current = _now;
        try {
          const _metrics = rafMonitor.getAllMetrics()["gpu-wrapper"];
          if (_metrics && _metrics.totalFrames > 10) {
            adaptiveControllerRef.current.update({ p95: _metrics.p95 });
          }
        } catch {}
      }
      const _rawW = video.videoWidth || 640;
      const _rawH = video.videoHeight || 360;
      const _capped = adaptiveControllerRef.current.getCappedSize(_rawW, _rawH);
      const _targetW = _capped.width;
      const _targetH = _capped.height;
      if (canvas.width !== _targetW || canvas.height !== _targetH) {
        const _prevTier = lastTierRef.current;
        const _newTier = adaptiveControllerRef.current.getTierLabel();
        canvas.width = _targetW;
        canvas.height = _targetH;
        if (_prevTier !== _newTier) {
          diagnostics.emit("adaptive-resolution-canvas-resize", {
            from: _prevTier,
            to: _newTier,
            raw: `${_rawW}x${_rawH}`,
            capped: `${_targetW}x${_targetH}`,
          });
          lastTierRef.current = _newTier;
        }
      }

      gl.viewport(0, 0, canvas.width, canvas.height);

      // ── Chunk 3: paused skip — zero upload/draw when paused, clean, frame unchanged ──
      const _currentTime = (video as HTMLVideoElement).currentTime ?? 0;
      const _isPaused = (video as HTMLVideoElement).paused ?? true;
      const _frameUnchanged = _currentTime === lastVideoTimeRef.current;
      const _canSkip = _isPaused && !uniformsDirtyRef.current && _frameUnchanged && firstFrameRendered;
      if (_canSkip) {
        _rafEnd();
        diagnostics.emit("gpu-wrapper-skip-paused", { currentTime: _currentTime });
        animationRef.current = requestAnimationFrame(render);
        return;
      }
      lastVideoTimeRef.current = _currentTime;

      // Upload video to existing texture — Chunk 3: texSubImage2D after first alloc
      gl.bindTexture(gl.TEXTURE_2D, tex);
      const _sizeChanged = !texAllocatedSizeRef.current || texAllocatedSizeRef.current.w !== canvas.width || texAllocatedSizeRef.current.h !== canvas.height;
      const _endUpload = phaseTimer.start("frameUpload");
      if (!texAllocatedRef.current || _sizeChanged) {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, video);
        texAllocatedRef.current = true;
        texAllocatedSizeRef.current = { w: canvas.width, h: canvas.height };
      } else {
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, video);
      }
      _endUpload();

      // ── DIAGNOSTIC: capture pre-effect video texture ──────────────────────────
      const repro = (window as any).__reproducer;
      if (repro && repro.captureNextPreview) {
        repro.captureNextPreview = false;
        const w = canvas.width, h = canvas.height;
        const tmpFb = gl.createFramebuffer();
        gl.bindFramebuffer(gl.FRAMEBUFFER, tmpFb);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
        const fbStatus = gl.checkFramebufferStatus(gl.FRAMEBUFFER);
        if (fbStatus === gl.FRAMEBUFFER_COMPLETE) {
          const pixels = new Uint8Array(w * h * 4);
          gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
          // Flip Y (WebGL reads bottom-up, Preview expects top-left origin)
          const flipped = new Uint8Array(w * h * 4);
          for (let y = 0; y < h; y++) {
            const srcRow = y * w * 4;
            const dstRow = (h - 1 - y) * w * 4;
            flipped.set(pixels.subarray(srcRow, srcRow + w * 4), dstRow);
          }
          const blob = new Blob([flipped], { type: "application/octet-stream" });
          const url = URL.createObjectURL(blob);
          const a = document.createElement("a");
          a.href = url;
          a.download = `pre_preview_video_source_${w}x${h}.rgba`;
          document.body.appendChild(a); a.click(); document.body.removeChild(a);
          URL.revokeObjectURL(url);
          console.log("[DIAG] Captured pre-preview video source:", a.download);
          if (repro._onCapture) {
            repro._onCapture({ type: "pre_effect", width: w, height: h, bytes: flipped.length });
          }
        }
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.deleteFramebuffer(tmpFb);
      }
      
      // Per-kind programs. Each effect kind is compiled into its own WebGL program
      // (see getOrBuildProgram / EFFECT_DEFINE) so no single program carries all
      // 15 dynamic branches — that was what made the single mega-program exceed
      // the D3D11/ANGLE linker budget and fail to link with an empty info log.
      // We start bound to the global program (no per-instance arm) and re-bind a
      // per-kind program on every pass below. Each program owns its own
      // uniform-location cache; getCachedUniform consults whichever is current.
      let currentProgram: WebGLProgram | null = program;
      let currentLocCache: Map<string, WebGLUniformLocation | null> = globalEntry ? globalEntry.locCache : new Map();
      gl.useProgram(currentProgram);

      // Bind vertex buffer and set up attributes
      gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
      gl.enableVertexAttribArray(posLoc);
      gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 16, 0);
      gl.enableVertexAttribArray(texLoc);
      gl.vertexAttribPointer(texLoc, 2, gl.FLOAT, false, 16, 8);

      // ── Chunk 3: per-program cached uniform lookup ──
      const getCachedUniform = (name: string): WebGLUniformLocation | null => {
        if (currentLocCache.has(name)) return currentLocCache.get(name) ?? null;
        const loc = gl.getUniformLocation(currentProgram!, name);
        currentLocCache.set(name, loc);
        return loc;
      };

      // Set uniforms
      const texLocUniform = getCachedUniform("u_texture");
      if (texLocUniform) gl.uniform1i(texLocUniform, 0);
      
      // Skip the expensive uniform upload batch when nothing has changed.
      // The GPU retains previously-set uniforms between frames, so we
      // only need to re-upload when the uniforms object is dirty.
      // The single-pass uniform upload that used to live here has been
      // replaced by the per-pass chain below (uploadEffectPassUniforms /
      // uploadGlobalGradingUniforms).

      // ── Multi-pass effect chain ────────────────────────────────────────────
      // One full-screen pass per effect instance, in authored stack order, each
      // reading the previous pass's texture — the same contract as the native
      // export path (`render_effect_stack` in crates/gpu/src/executor.rs).
      //
      // Why a chain instead of one pass: a single pass can only bind one value
      // per uniform, so it can only ever represent ONE instance per effect
      // kind. Two "Brightness" effects therefore collapsed into whatever the
      // last instance wrote. Passing each instance through its own pass makes
      // the count and the order real.
      //
      // Frame-global grading rides on the LAST pass so it is applied exactly
      // once, on top of the fully stacked result. When there are no per-instance
      // passes at all we still run a single identity pass for global grading.
      const passes = uniforms.passes ?? [];
      const passCount = passes.length;

      // Fix 6 tap: the whole per-instance chain (draws + intermediate binds) is
      // one measurable unit, so its cost can be attributed against the frame
      // budget and against the pass count it actually ran.
      const _endEffectChain = phaseTimer.start("effectChain");

      if (passCount === 0) {
        // Global-grading-only frame (or nothing at all). Bind the global program
        // (no per-instance arm) and apply frame-global grading exactly once.
        currentProgram = program;
        currentLocCache = globalEntry ? globalEntry.locCache : new Map();
        gl.useProgram(currentProgram);
        gl.uniform1f(getCachedUniform("u_effectCount"), uniforms.effectCount);
        // This lone pass samples the DOM source, so it owns the one flip.
        gl.uniform1f(getCachedUniform("u_flipY"), flipYForPass(0));
        // Frame-global grading (not per-instance) — apply exactly once on this lone pass.
        uploadGlobalGradingUniforms(gl, getCachedUniform, uniforms, true);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      } else {
        const srcTex = texRef.current;
        if (!srcTex) throw new Error("effect chain: source texture missing");

        // Ping-pong targets, lazily created and reused across frames so a
        // multi-pass chain costs no per-frame allocation (fix 5b).
        const targets = getChainTargets(gl, canvas.width, canvas.height, 2);
        let srcForPass: WebGLTexture = srcTex;
        let targetIdx = 0;

        // `executed` counts passes that actually drew. The flip and the
        // ping-pong advance are keyed on it — NOT on the loop index `i` —
        // so a skipped (program-build-failed) pass changes neither parity
        // nor which framebuffer the next pass samples. Keying on `i` made
        // orientation alternate after any skip, i.e. "effect 2 flips it".
        let executed = 0;
        for (let i = 0; i < passCount; i++) {
          const pass = passes[i];
          const isLast = i === passCount - 1;

          // Bind this pass's per-kind program (built and cached on first use).
          const entry = getOrBuildProgram(pass.kind);
          if (!entry) {
            // Skip WITHOUT touching the chain state: the next pass must
            // sample the same `srcForPass` with the same executed parity as
            // if this pass did not exist. Advancing here would point the
            // sampler at an unwritten target with a shifted flip.
            continue;
          }
          const dst: WebGLTexture | null = isLast
            ? null // last pass renders to the canvas
            : targets[targetIdx].texture;

          gl.bindFramebuffer(gl.FRAMEBUFFER, isLast ? null : targets[targetIdx].framebuffer);
          // Each target is exactly canvas-sized (see getChainTargets), but
          // set the viewport per pass so a mid-chain canvas resize can never
          // stretch one pass relative to the others and mask as a flip.
          gl.viewport(0, 0, canvas.width, canvas.height);
          currentProgram = entry.program;
          currentLocCache = entry.locCache;
          gl.useProgram(currentProgram);

          // Point the sampler at the previous pass's output.
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, srcForPass);
          gl.uniform1i(getCachedUniform("u_texture"), 0);

          // Per-instance texel size for blur/sharpen kernels (B2 fix: this uniform
          // was declared and read by the shader but never uploaded, so every
          // kernel sampled a single texel and the effect was visually inert).
          gl.uniform2f(getCachedUniform("u_texelSize"), 1 / canvas.width, 1 / canvas.height);
          gl.uniform1f(getCachedUniform("u_effectCount"), 1);
          // The ONE flip. Executed pass 0 samples the DOM source and needs
          // it; every later executed pass samples a ping-pong FBO, which
          // this same vertex shader already wrote pre-flipped, so flipping
          // again would turn the image over — once per extra effect. See
          // VERTEX_SHADER for the derivation. (`executed === 0` is exactly
          // "sampling `srcTex`": `srcForPass` only ever becomes a chain
          // target after the first successful draw.)
          gl.uniform1f(getCachedUniform("u_flipY"), flipYForExecutedPass(executed));
          uploadEffectPassUniforms(gl, getCachedUniform, pass);

          // Global grading only on the final pass.
          uploadGlobalGradingUniforms(gl, getCachedUniform, uniforms, isLast);

          gl.clearColor(0, 0, 0, 0);
          gl.clear(gl.COLOR_BUFFER_BIT);
          gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

          if (!isLast) {
            srcForPass = dst as WebGLTexture;
            targetIdx = 1 - targetIdx;
          }
          executed++;
        }
      }
      _endEffectChain();

      // B4: the per-frame uniform batch above consumed the dirty flag — clear it
      // so a paused, unchanged frame can take the early-skip path (line 3938)
      // instead of re-uploading + redrawing forever. The skip path returns
      // before this point, so it never clears the flag and a pending change is
      // never lost.
      uniformsDirtyRef.current = false;

      // ── DIAGNOSTIC: capture post-effect rendered frame ─────────────────────────
      const repro2 = (window as any).__reproducer;
      if (repro2 && repro2.captureNextPreviewPost) {
        repro2.captureNextPreviewPost = false;
        const w = canvas.width, h = canvas.height;
        const pixels = new Uint8Array(w * h * 4);
        gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
        // Flip Y for top-left origin
        const flipped = new Uint8Array(w * h * 4);
        for (let y = 0; y < h; y++) {
          const srcRow = y * w * 4;
          const dstRow = (h - 1 - y) * w * 4;
          flipped.set(pixels.subarray(srcRow, srcRow + w * 4), dstRow);
        }
        const blob = new Blob([flipped], { type: "application/octet-stream" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = `post_preview_all_effects_${w}x${h}.rgba`;
        document.body.appendChild(a); a.click(); document.body.removeChild(a);
        URL.revokeObjectURL(url);
        console.log("[DIAG] Captured post-preview all effects:", a.download);
        if (repro2._onCapture) {
          repro2._onCapture({ type: "post_effect", width: w, height: h, bytes: flipped.length });
        }
      }

      if (!firstFrameRendered) {
        dbg("gpu", `GpuVideoWrapper: FIRST FRAME rendered`, {
          videoWidth: video.videoWidth,
          videoHeight: video.videoHeight,
          effectCount: uniforms.effectCount,
        });
        // ── Chunk 0: first-draw timing (answers "What happens on the first draw?") ──
        const _lastInit: any = (window as any).__gpuWrapperLastInitTiming;
        const _firstDrawMs = _lastInit ? Number((performance.now() - (_lastInit._initWallTime ?? performance.now())).toFixed(2)) : undefined;
        diagnostics.emit("gpu-wrapper-first-draw", {
          videoWidth: video.videoWidth,
          videoHeight: video.videoHeight,
          canvasWidth: canvas.width,
          canvasHeight: canvas.height,
          effectCount: uniforms.effectCount,
          renderMs: Number((performance.now() - renderStart).toFixed(2)),
          timeSinceInitMs: _firstDrawMs,
          timestamp: performance.now(),
        });
        setFirstFrameRendered(true);
      }

      const renderMs = performance.now() - renderStart;
      // ── Chunk 0: per-frame timing (answers frame-time distribution) ──
      //
      // Fix 6 tap: `present` is the hand-off of the finished frame to the
      // compositor. In WebGL this is implicit in the final draw, so it is
      // measured as the tail of the frame after the chain has run — which is
      // exactly the share of the budget that is neither upload nor effects.
      // It is what distinguishes "the effect chain is slow" from "the canvas
      // is being composited slowly", a distinction the lag report could not
      // make without this number.
      phaseTimer.start("present")();
      _rafEnd();
      if (renderMs > 8) {
        dbgThrottled("gpu", `GpuVideoWrapper: SLOW RENDER`, {
          renderMs: renderMs.toFixed(1),
          effectCount: uniforms.effectCount,
        });
        // Emit slow-frame for baseline (gated to avoid spam: only when >16ms, the budget threshold)
        if (renderMs > 16) {
          diagnostics.emit("gpu-wrapper-slow-frame", {
            renderMs: Number(renderMs.toFixed(2)),
            effectCount: uniforms.effectCount,
            canvasWidth: canvas.width,
            canvasHeight: canvas.height,
            timestamp: performance.now(),
          });
        }
      }
    } catch (e) {
      try { _rafEnd(); } catch {}
      console.error("[GpuVideoWrapper] Render error:", e);
    }

    animationRef.current = requestAnimationFrame(render);
  }, []);
  
  // Initialize WebGL when effects change
  useLayoutEffect(() => {
    if (!hasGpu) {
      console.log("[GpuVideoWrapper] No GPU effects, skipping WebGL");
      return;
    }
    
    console.log("[GpuVideoWrapper] Starting WebGL init", { canvasExists: !!canvasRef.current, hasGpu, effects: effects?.map(e => ({ kind: e.kind, enabled: e.enabled })) });

    // Reset first frame flag when effects change so video stays visible during re-init
    setFirstFrameRendered(false);

    initWebGL();
  }, [hasGpu, initWebGL]);
  
  // Start render loop
  useEffect(() => {
    if (!webglReady || !hasGpu) return;
    
    dbg("gpu", `GpuVideoWrapper: Starting render loop`, {
      hasGpu,
      webglReady,
      effects: effects?.map((e) => e.kind),
    });
    render();
    
    return () => {
      dbg("gpu", `GpuVideoWrapper: Stopping render loop`);
      if (animationRef.current) {
        cancelAnimationFrame(animationRef.current);
      }
    };
  }, [webglReady, hasGpu]);

  // ============================================
  // RENDER
  // ============================================
  
  // No GPU effects - use CSS (never reached for Lumetri)
  if (!hasGpu) {
    return (
      <div className={className} style={{ width, height, filter: combinedCssFilter || undefined, ...maskStyle }}>
        {children}
      </div>
    );
  }
  
  // Render with WebGL (GPU pipeline)
  return (
    <div 
      ref={containerRef}
      className={className}
      style={{ 
        position: "relative", 
        width, 
        height,
        ...maskStyle,
      }}
    >
      {/* WebGL canvas - show only after first frame is rendered to avoid black flash */}
      <canvas
        ref={canvasRef}
        data-scope-source="gpu"
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          width: "100%",
          height: "100%",
          zIndex: 1,
          opacity: firstFrameRendered ? 1 : 0,
          pointerEvents: "none"
        }}
      />
      {/* Video element - visible until canvas has rendered, then hidden but still provides source */}
      <div style={{ position: "absolute", top: 0, left: 0, width: "100%", height: "100%", opacity: firstFrameRendered ? 0 : 1, zIndex: 0 }}>
        {children}
      </div>
    </div>
  );
}