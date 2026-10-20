/**
 * ColorGradingEngine.ts
 * ─────────────────────────────────────────────────────────────
 * GPU-based color grading engine following OpenReel architecture.
 *
 * IMPORTANT: This file is being migrated to use shared grading helpers.
 * The grading/* modules contain canonical math for:
 * - Color wheel transformations
 * - Tonal masks (shadow/midtone/highlight weights)
 * - HSL secondary masking
 * - Vignette computation
 *
 * All new shader code should use the canonical grading snippets.
 * Legacy shaders will be migrated in phases.
 *
 * ══════════════════════════════════════════════════════════════════════
 * DEPRECATED — REFERENCE ONLY. THE LIVE RENDERER IS THE AUTHORITY.
 * ══════════════════════════════════════════════════════════════════════
 *
 * This engine is NOT the rendering path. The shipped desktop app renders
 * through Rust: the CPU renderer (`rust/export/crates/renderer/src/lumetri.rs`)
 * and the WGSL kernel (`rust/export/crates/gpu/src/executor.rs`) own the
 * grading, and they execute the passes IN THE RIGHT ORDER — including
 * Curves, which the live path really does run.
 *
 * This module is a REFERENCE IMPLEMENTATION kept for the parts of the
 * codebase that still import it (`render/effect-executor.ts` and the boot
 * hook in `editor.tsx`). Nothing in the mounted program-monitor path calls
 * `process()` and uses its result: `EffectExecutor.executeLumetriEffect`
 * fires `process()` and then renders the STANDARD effect pass, and the
 * browser monitor itself paints native pixels.
 *
 * Consequence: the pass order in `process()` below is NOT the product's
 * pass order, and this file must not be treated as a specification. Do not
 * "fix" it into a second source of truth — change the Rust renderer, which
 * is the authority.
 */

import type { LumetriColorParams } from "../engine/lumetri-types";
import { webglTracker } from "./webgl-tracker";

// Import canonical grading utilities for future shader generation
// These will replace inline shader math in future versions
import {
  computeTonalWeights,
  getAllGradingSnippets
} from "./grading";

export interface ColorWheelParams {
  shadows: { r: number; g: number; b: number };
  midtones: { r: number; g: number; b: number };
  highlights: { r: number; g: number; b: number };
  shadowsLift: number;
  midtonesGamma: number;
  highlightsGain: number;
  shadowsAmount: number;
  midtonesAmount: number;
  highlightsAmount: number;
}

export interface CurvesParams {
  rgb: Array<{ x: number; y: number }>;
  red: Array<{ x: number; y: number }>;
  green: Array<{ x: number; y: number }>;
  blue: Array<{ x: number; y: number }>;
}

export interface HSLParams {
  hueRange: { min: number; max: number };
  saturationRange: { min: number; max: number };
  lumaRange: { min: number; max: number };
  hueShift: number;
  satShift: number;
  lumShift: number;
}

export interface LUTParams {
  data: Uint8Array;
  size: number;
  intensity: number;
}

export interface GradingResult {
  texture: WebGLTexture;
  processingTime: number;
}

export interface GradingEngineConfig {
  width: number;
  height: number;
  enableFloatTextures: boolean;
  enableLinearProcessing: boolean;
}

const VERTEX_SHADER = `#version 300 es
precision highp float;
in vec2 a_position;
in vec2 a_texCoord;
out vec2 v_texCoord;
void main() {
  gl_Position = vec4(a_position, 0.0, 1.0);
  v_texCoord = a_texCoord;
}
`;

// Color Wheels Shader - FIXED: Rec.709 luma + soft overlapping masks
// NOTE: Should migrate to grading/tonal-masks.ts for canonical math
const COLOR_WHEELS_SHADER = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;

uniform sampler2D u_texture;
uniform vec3 u_shadows;
uniform vec3 u_midtones;
uniform vec3 u_highlights;
uniform float u_shadowsLift;
uniform float u_midtonesGamma;
uniform float u_highlightsGain;
uniform float u_shadowsAmount;
uniform float u_midtonesAmount;
uniform float u_highlightsAmount;

void main() {
  vec4 color = texture(u_texture, v_texCoord);
  
  // FIXED: Use Rec.709 luma (0.2126, 0.7152, 0.0722) instead of 0.299, 0.587, 0.114
  float luma = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
  
  // FIXED: Soft overlapping masks (same as grading/tonal-masks.ts)
  float shadowWeight = 1.0 - smoothstep(0.25, 0.45, luma);
  float highlightWeight = smoothstep(0.55, 0.75, luma);
  float midtoneWeight = 1.0 - shadowWeight - highlightWeight;
  
  // Normalize weights to prevent explosion
  float weightSum = shadowWeight + midtoneWeight + highlightWeight + 1e-6;
  shadowWeight /= weightSum;
  midtoneWeight /= weightSum;
  highlightWeight /= weightSum;
  
  // Chroma decomposition for luma-preserving application
  vec3 C = color.rgb - vec3(luma);
  
  // FIXED: Apply bias as chroma offset (not additive RGB)
  vec3 C2 = C + u_shadows * shadowWeight * u_shadowsAmount +
                 u_midtones * midtoneWeight * u_midtonesAmount +
                 u_highlights * highlightWeight * u_highlightsAmount;
  
  vec3 rgb = vec3(luma) + C2;
  
  rgb = rgb + vec3(u_shadowsLift * shadowWeight);
  rgb = pow(rgb, vec3(1.0 / u_midtonesGamma));
  rgb = rgb * (1.0 + (u_highlightsGain - 1.0) * highlightWeight);
  
  fragColor = vec4(clamp(rgb, 0.0, 1.0), color.a);
}
`;

// Curves Shader - 1D LUT texture sampling
const CURVES_SHADER = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;

uniform sampler2D u_texture;
uniform sampler2D u_curveLUT;

void main() {
  vec4 color = texture(u_texture, v_texCoord);
  
  // Sample curve LUT (R at 0.125, G at 0.375, B at 0.625, Master at 0.875)
  float r = texture(u_curveLUT, vec2(color.r, 0.125)).r;
  float g = texture(u_curveLUT, vec2(color.g, 0.375)).r;
  float b = texture(u_curveLUT, vec2(color.b, 0.625)).r;
  float master = texture(u_curveLUT, vec2((r + g + b) / 3.0, 0.875)).r;
  
  fragColor = vec4(master, master, master, color.a);
}
`;

// HSL Secondary Shader - FIXED: soft feathering with smoothstep
// NOTE: Should migrate to grading/hsl-secondary.ts for canonical math
const HSL_SHADER = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;

uniform sampler2D u_texture;
uniform float u_hueMin;
uniform float u_hueMax;
uniform float u_satMin;
uniform float u_satMax;
uniform float u_lumMin;
uniform float u_lumMax;
uniform float u_hueShift;
uniform float u_satShift;
uniform float u_lumShift;
uniform float u_feather; // Added feather parameter

vec3 rgb2hsl(vec3 c) {
  float maxC = max(max(c.r, c.g), c.b);
  float minC = min(min(c.r, c.g), c.b);
  float l = (maxC + minC) / 2.0;
  if (maxC == minC) return vec3(0.0, 0.0, l);
  float d = maxC - minC;
  float s = l > 0.5 ? d / (2.0 - maxC - minC) : d / (maxC + minC);
  float h;
  if (maxC == c.r) h = (c.g - c.b) / d + (c.g < c.b ? 6.0 : 0.0);
  else if (maxC == c.g) h = (c.b - c.r) / d + 2.0;
  else h = (c.r - c.g) / d + 4.0;
  return vec3(h / 6.0, s, l);
}

vec3 hsl2rgb(vec3 hsl) {
  if (hsl.y == 0.0) return vec3(hsl.z);
  float q = hsl.z < 0.5 ? hsl.z * (1.0 + hsl.y) : hsl.z + hsl.y - hsl.z * hsl.y;
  float p = 2.0 * hsl.z - q;
  // Inline hue conversion (no nested functions in GLSL)
  float r = 0.0, g = 0.0, b = 0.0;
  float t = hsl.x + 1.0/3.0;
  float tn = t;
  if (tn < 0.0) tn += 1.0;
  if (tn > 1.0) tn -= 1.0;
  if (tn < 1.0/6.0) r = p + (q - p) * 6.0 * tn;
  else if (tn < 1.0/2.0) r = q;
  else if (tn < 2.0/3.0) r = p + (q - p) * (2.0/3.0 - tn) * 6.0;
  else r = p;
  tn = hsl.x;
  if (tn < 0.0) tn += 1.0;
  if (tn > 1.0) tn -= 1.0;
  if (tn < 1.0/6.0) g = p + (q - p) * 6.0 * tn;
  else if (tn < 1.0/2.0) g = q;
  else if (tn < 2.0/3.0) g = p + (q - p) * (2.0/3.0 - tn) * 6.0;
  else g = p;
  tn = hsl.x - 1.0/3.0;
  if (tn < 0.0) tn += 1.0;
  if (tn > 1.0) tn -= 1.0;
  if (tn < 1.0/6.0) b = p + (q - p) * 6.0 * tn;
  else if (tn < 1.0/2.0) b = q;
  else if (tn < 2.0/3.0) b = p + (q - p) * (2.0/3.0 - tn) * 6.0;
  else b = p;
  return vec3(r, g, b);
}

void main() {
  vec4 color = texture(u_texture, v_texCoord);
  vec3 hsl = rgb2hsl(color.rgb);
  
  // FIXED: Use smoothstep for soft feathering instead of hard step()
  // Rec.709 luma for better Premiere parity
  float luma = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
  
  // Soft hue mask with feather
  float feather = u_feather * 0.1; // Normalize feather to 0-1 range
  float hueEdgeSize = (u_hueMax - u_hueMin) * feather;
  float hueMask = smoothstep(u_hueMin / 360.0 - hueEdgeSize, u_hueMin / 360.0, hsl.x) * 
                  smoothstep(u_hueMax / 360.0 + hueEdgeSize, u_hueMax / 360.0, hsl.x);
  
  // Soft saturation mask
  float satEdgeSize = (u_satMax - u_satMin) * feather;
  float satMask = smoothstep(u_satMin / 100.0 - satEdgeSize, u_satMin / 100.0, hsl.y) * 
                  smoothstep(u_satMax / 100.0 + satEdgeSize, u_satMax / 100.0, hsl.y);
  
  // Soft luma mask (using Rec.709 luma)
  float lumEdgeSize = (u_lumMax - u_lumMin) * feather;
  float lumMask = smoothstep(u_lumMin / 100.0 - lumEdgeSize, u_lumMin / 100.0, luma) * 
                  smoothstep(u_lumMax / 100.0 + lumEdgeSize, u_lumMax / 100.0, luma);
  
  float mask = hueMask * satMask * lumMask;
  
  hsl.x = fract(hsl.x + u_hueShift / 360.0);
  hsl.y = clamp(hsl.y + u_satShift / 100.0, 0.0, 1.0);
  hsl.z = clamp(hsl.z + u_lumShift / 100.0, 0.0, 1.0);
  
  vec3 rgb = hsl2rgb(hsl);
  rgb = mix(color.rgb, rgb, mask);
  
  fragColor = vec4(clamp(rgb, 0.0, 1.0), color.a);
}
`;

// LUT Shader - 3D LUT with trilinear interpolation
const LUT_SHADER = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;

uniform sampler2D u_texture;
uniform sampler2D u_lut;
uniform float u_lutSize;
uniform float u_intensity;

void main() {
  vec4 color = texture(u_texture, v_texCoord);
  
  float blueSlice = color.b * (u_lutSize - 1.0);
  float blueSliceFloor = floor(blueSlice);
  float blueSliceCeil = ceil(blueSlice);
  float blueFrac = blueSlice - blueSliceFloor;
  
  vec2 quad1 = vec2((blueSliceFloor + color.r) / u_lutSize, color.g);
  vec2 quad2 = vec2((blueSliceCeil + color.r) / u_lutSize, color.g);
  
  vec3 lutColor1 = texture(u_lut, quad1).rgb;
  vec3 lutColor2 = texture(u_lut, quad2).rgb;
  vec3 lutColor = mix(lutColor1, lutColor2, blueFrac);
  
  vec3 result = mix(color.rgb, lutColor, u_intensity);
  fragColor = vec4(result, color.a);
}
`;

// Basic Correction Shader
const BASIC_SHADER = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;

uniform sampler2D u_texture;
uniform float u_exposure;
uniform float u_contrast;
uniform float u_highlights;
uniform float u_shadows;
uniform float u_whites;
uniform float u_blacks;
uniform float u_saturation;

void main() {
  vec4 color = texture(u_texture, v_texCoord);
  
  color.rgb *= pow(2.0, u_exposure);
  color.rgb = (color.rgb - 0.5) * u_contrast + 0.5;
  
  float luma = dot(color.rgb, vec3(0.299, 0.587, 0.114));
  float highlightMask = smoothstep(0.5, 1.0, luma);
  float shadowMask = 1.0 - smoothstep(0.0, 0.5, luma);
  
  color.rgb += u_highlights * highlightMask;
  color.rgb += u_shadows * shadowMask;
  color.rgb = color.rgb + u_whites * smoothstep(0.8, 1.0, luma) - u_blacks * (1.0 - smoothstep(0.0, 0.2, luma));
  
  float gray = luma;
  color.rgb = mix(vec3(gray), color.rgb, u_saturation);
  
  fragColor = vec4(clamp(color.rgb, 0.0, 1.0), color.a);
}
`;

// Vignette Shader - FIXED: proper roundness and feather
// NOTE: Should migrate to grading/vignette.ts for canonical math
const VIGNETTE_SHADER = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;

uniform sampler2D u_texture;
uniform float u_amount;
uniform float u_midpoint;
uniform float u_roundness;
uniform float u_feather;
uniform float u_invert;

void main() {
  vec4 color = texture(u_texture, v_texCoord);
  
  if (u_amount == 0.0) {
    fragColor = color;
    return;
  }
  
  // FIXED: Proper roundness using Y-axis scaling (not distance multiplication)
  vec2 uv = v_texCoord * 2.0 - 1.0;
  
  // Apply roundness as Y-axis scale factor
  float roundnessFactor = 1.0 + (u_roundness / 100.0);
  vec2 scaledUV = vec2(uv.x, uv.y * roundnessFactor);
  float dist = length(scaledUV);
  
  // FIXED: Proper feather band - inner edge = midpoint, outer edge = midpoint + feather
  float innerEdge = u_midpoint;
  float featherNorm = u_feather;
  float outerEdge = min(1.0, innerEdge + featherNorm);
  
  float vignette = 1.0 - smoothstep(innerEdge, outerEdge, dist);
  
  // Invert: flip the vignette (center becomes edge, edge becomes center)
  if (u_invert > 0.5) {
    vignette = 1.0 - vignette;
  }
  
  // FIXED: Handle negative amount (lighten) vs positive (darken)
  float normalizedAmount = u_amount;
  if (normalizedAmount > 0.0) {
    color.rgb *= (1.0 - vignette * normalizedAmount);
  } else {
    color.rgb = color.rgb + (1.0 - color.rgb) * vignette * abs(normalizedAmount);
  }
  
  fragColor = vec4(clamp(color.rgb, 0.0, 1.0), color.a);
}
`;

// Linear/Gamma for proper color pipeline
const LINEAR_SHADER = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;
uniform sampler2D u_texture;
uniform int u_mode; // 0 = pass through, 1 = to linear, 2 = to gamma
void main() {
  vec4 color = texture(u_texture, v_texCoord);
  if (u_mode == 1) color.rgb = pow(color.rgb, vec3(2.2));
  else if (u_mode == 2) color.rgb = pow(color.rgb, vec3(1.0 / 2.2));
  fragColor = color;
}
`;

interface ShaderProgram {
  program: WebGLProgram;
  uniforms: Map<string, WebGLUniformLocation>;
}

export class ColorGradingEngine {
  private canvas: OffscreenCanvas | null = null;
  private gl: WebGL2RenderingContext | null = null;
  private shaders: Map<string, ShaderProgram> = new Map();
  private quadBuffer: WebGLBuffer | null = null;
  private texCoordBuffer: WebGLBuffer | null = null;
  private config: GradingEngineConfig;
  private initialized = false;

  constructor(config: Partial<GradingEngineConfig> = {}) {
    this.config = {
      width: config.width ?? 1920,
      height: config.height ?? 1080,
      enableFloatTextures: config.enableFloatTextures ?? true,
      enableLinearProcessing: config.enableLinearProcessing ?? true,
    };
  }

  async initialize(canvas?: HTMLCanvasElement): Promise<boolean> {
    if (this.initialized) return true;

    const targetCanvas = canvas || document.createElement("canvas");
    targetCanvas.width = this.config.width;
    targetCanvas.height = this.config.height;

    const gl = targetCanvas.getContext("webgl2", {
      preserveDrawingBuffer: true,
      premultipliedAlpha: true,
      alpha: true,
    }) as WebGL2RenderingContext;

    if (!gl) {
      console.error("ColorGradingEngine: WebGL2 not supported");
      return false;
    }

    this.canvas = targetCanvas as unknown as OffscreenCanvas;
    this.gl = gl;

    // Enable float textures
    if (this.config.enableFloatTextures) {
      gl.getExtension("EXT_color_buffer_float");
      gl.getExtension("OES_texture_float_linear");
    }

    // Setup geometry
    this.quadBuffer = gl.createBuffer()!;
    webglTracker.trackCreate("buffers", "grading");
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quadBuffer);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
      gl.STATIC_DRAW,
    );

    this.texCoordBuffer = gl.createBuffer()!;
    webglTracker.trackCreate("buffers", "grading");
    gl.bindBuffer(gl.ARRAY_BUFFER, this.texCoordBuffer);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([0, 1, 1, 1, 0, 0, 1, 0]),
      gl.STATIC_DRAW,
    );

    // Compile grading shaders
    // NOTE: the "curves" shader is compiled but never RUN by this engine
    // (see the deprecation note at the top of this file and the Pass 4
    // comment in `process()`); it is kept so the reference implementation
    // stays complete.
    this.compileShader("basic", VERTEX_SHADER, BASIC_SHADER);
    this.compileShader("colorWheels", VERTEX_SHADER, COLOR_WHEELS_SHADER);
    this.compileShader("curves", VERTEX_SHADER, CURVES_SHADER);
    this.compileShader("hsl", VERTEX_SHADER, HSL_SHADER);
    this.compileShader("lut", VERTEX_SHADER, LUT_SHADER);
    this.compileShader("vignette", VERTEX_SHADER, VIGNETTE_SHADER);
    this.compileShader("linear", VERTEX_SHADER, LINEAR_SHADER);

    this.initialized = true;
    return true;
  }

  private compileShader(name: string, vertexSrc: string, fragmentSrc: string): void {
    const gl = this.gl!;

    const vertexShader = gl.createShader(gl.VERTEX_SHADER)!;
    gl.shaderSource(vertexShader, vertexSrc);
    gl.compileShader(vertexShader);
    if (!gl.getShaderParameter(vertexShader, gl.COMPILE_STATUS)) {
      console.error(`ColorGradingEngine: Vertex shader error: ${gl.getShaderInfoLog(vertexShader)}`);
    }

    const fragmentShader = gl.createShader(gl.FRAGMENT_SHADER)!;
    gl.shaderSource(fragmentShader, fragmentSrc);
    gl.compileShader(fragmentShader);
    if (!gl.getShaderParameter(fragmentShader, gl.COMPILE_STATUS)) {
      console.error(`ColorGradingEngine: Fragment shader error: ${gl.getShaderInfoLog(fragmentShader)}`);
    }

    const program = gl.createProgram()!;
    gl.attachShader(program, vertexShader);
    gl.attachShader(program, fragmentShader);
    gl.linkProgram(program);

    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error(`ColorGradingEngine: Program link error: ${gl.getProgramInfoLog(program)}`);
    }

    webglTracker.trackCreate("programs", "grading");
    webglTracker.trackCreate("shaders", "grading");
    webglTracker.trackCreate("shaders", "grading");

    const uniforms = new Map<string, WebGLUniformLocation>();
    const numUniforms = gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS);
    for (let i = 0; i < numUniforms; i++) {
      const info = gl.getActiveUniform(program, i);
      if (info) {
        uniforms.set(info.name, gl.getUniformLocation(program, info.name)!);
      }
    }

    this.shaders.set(name, { program, uniforms });
    gl.deleteShader(vertexShader);
    gl.deleteShader(fragmentShader);
  }

  /**
   * Process Lumetri params through full grading pipeline
   * Returns the final output texture
   */
  async process(
    inputTexture: WebGLTexture,
    params: Partial<LumetriColorParams>,
    outputSize: { width: number; height: number }
  ): Promise<WebGLTexture | null> {
    if (!this.initialized || !this.gl) return null;

    const gl = this.gl;
    let currentTexture = inputTexture;
    let targetTexture: WebGLTexture | null = null;

    try {
      // Pass 1: Linearization
      if (this.config.enableLinearProcessing) {
        const old = targetTexture;
        targetTexture = this.createRenderTarget(outputSize);
        if (old) gl.deleteTexture(old);
        currentTexture = this.runPass("linear", currentTexture, targetTexture, { mode: 1 }, outputSize);
      }

      // Pass 2: Basic Correction (exposure, contrast, etc.)
      if (params.basicCorrection?.enabled !== false && params.basicCorrection) {
        const old = targetTexture;
        targetTexture = this.createRenderTarget(outputSize);
        if (old) gl.deleteTexture(old);
        const bc = params.basicCorrection;
        currentTexture = this.runPass("basic", currentTexture, targetTexture, {
          u_exposure: bc.light?.exposure ?? 0,
          u_contrast: 1 + ((bc.light?.contrast ?? 0) / 100),
          u_highlights: ((bc.light?.highlights ?? 0) / 100),
          u_shadows: ((bc.light?.shadows ?? 0) / 100),
          u_whites: ((bc.light?.whites ?? 0) / 100),
          u_blacks: ((bc.light?.blacks ?? 0) / 100),
          u_saturation: (bc.whiteBalance?.saturation ?? 100) / 100,
        }, outputSize);
      }

      // Pass 3: Color Wheels
      if (params.colorWheelsAndMatch?.enabled !== false && params.colorWheelsAndMatch) {
        const old = targetTexture;
        targetTexture = this.createRenderTarget(outputSize);
        if (old) gl.deleteTexture(old);
        const cw = params.colorWheelsAndMatch;
        currentTexture = this.runPass("colorWheels", currentTexture, targetTexture, {
          u_shadows: [(cw.shadows?.r ?? 0) / 100, (cw.shadows?.g ?? 0) / 100, (cw.shadows?.b ?? 0) / 100],
          u_midtones: [(cw.midtones?.r ?? 0) / 100, (cw.midtones?.g ?? 0) / 100, (cw.midtones?.b ?? 0) / 100],
          u_highlights: [(cw.highlights?.r ?? 0) / 100, (cw.highlights?.g ?? 0) / 100, (cw.highlights?.b ?? 0) / 100],
          u_shadowsLift: 0,
          u_midtonesGamma: 1,
          u_highlightsGain: 1,
          u_shadowsAmount: (cw.shadowsAmount ?? 0) / 100,
          u_midtonesAmount: (cw.midtonesAmount ?? 0) / 100,
          u_highlightsAmount: (cw.highlightsAmount ?? 0) / 100,
        }, outputSize);
      }

      // Pass 4: Curves — NOT IMPLEMENTED IN THIS ENGINE, BY DESIGN.
      //
      // The pass order here mirrors the live renderer's (Curves sit between
      // the colour wheels and the HSL secondary), but the CURVES_SHADER
      // needs a curve-LUT texture that this engine never builds, so running
      // it would produce garbage rather than a curve. The previous code
      // left an EMPTY `if` block here, which read like "curves are applied"
      // while doing nothing.
      //
      // Curves ARE applied by the live renderer (the Rust CPU renderer and
      // the WGSL kernel both execute them in this position). This reference
      // engine simply does not implement them. See the deprecation note at
      // the top of this file.

      // Pass 5: HSL Secondary
      if (params.hslSecondary?.enabled !== false && params.hslSecondary) {
        const old = targetTexture;
        targetTexture = this.createRenderTarget(outputSize);
        if (old) gl.deleteTexture(old);
        const hsl = params.hslSecondary;
        currentTexture = this.runPass("hsl", currentTexture, targetTexture, {
          u_hueMin: hsl.selector?.hueRange?.min ?? 0,
          u_hueMax: hsl.selector?.hueRange?.max ?? 360,
          u_satMin: hsl.selector?.saturationRange?.min ?? 0,
          u_satMax: hsl.selector?.saturationRange?.max ?? 100,
          u_lumMin: hsl.selector?.lumaRange?.min ?? 0,
          u_lumMax: hsl.selector?.lumaRange?.max ?? 100,
          u_hueShift: hsl.correction?.temperature ?? 0,
          u_satShift: hsl.correction?.saturation ?? 0,
          u_lumShift: hsl.correction?.contrast ?? 0,
        }, outputSize);
      }

      // Pass 6: Vignette
      if (params.vignette?.enabled !== false && params.vignette) {
        const old = targetTexture;
        targetTexture = this.createRenderTarget(outputSize);
        if (old) gl.deleteTexture(old);
        const v = params.vignette;
        currentTexture = this.runPass("vignette", currentTexture, targetTexture, {
          u_amount: (v.amount ?? 0) / 100,
          u_midpoint: (v.midpoint ?? 50) / 100,
          u_roundness: 1 + (v.roundness ?? 0) / 100,
          u_feather: (v.feather ?? 50) / 100,
          u_invert: v.invert ? 1.0 : 0.0,
        }, outputSize);
      }

      // Pass 7: Gamma encoding
      if (this.config.enableLinearProcessing) {
        const old = targetTexture;
        targetTexture = this.createRenderTarget(outputSize);
        if (old) gl.deleteTexture(old);
        currentTexture = this.runPass("linear", currentTexture, targetTexture, { mode: 2 }, outputSize);
      }

      return currentTexture;
    } catch (error) {
      console.error("ColorGradingEngine: Pipeline error", error);
      return inputTexture;
    }
  }

  private runPass(
    shaderName: string,
    inputTexture: WebGLTexture,
    outputTexture: WebGLTexture,
    uniforms: Record<string, unknown>,
    size: { width: number; height: number }
  ): WebGLTexture {
    const gl = this.gl!;
    const shader = this.shaders.get(shaderName)!;
    if (!shader) return inputTexture;

    const fb = gl.createFramebuffer()!;
    webglTracker.trackCreate("framebuffers", "grading");
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, outputTexture, 0);

    gl.viewport(0, 0, size.width, size.height);
    gl.useProgram(shader.program);

    // Bind texture
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, inputTexture);
    const texLoc = shader.uniforms.get("u_texture");
    if (texLoc) gl.uniform1i(texLoc, 0);

    // Set uniforms
    for (const [name, value] of Object.entries(uniforms)) {
      const loc = shader.uniforms.get(name);
      if (!loc) continue;
      if (typeof value === "number") {
        gl.uniform1f(loc, value);
      } else if (Array.isArray(value)) {
        if (value.length === 3) gl.uniform3f(loc, value[0], value[1], value[2]);
        else if (value.length === 2) gl.uniform2f(loc, value[0], value[1]);
      } else if (typeof value === "object" && value !== null && "mode" in value) {
        const mode: unknown = value.mode;
        if (typeof mode === "number") gl.uniform1i(loc, mode);
      }
    }

    // Draw
    this.setupVertexAttributes(shader);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.deleteFramebuffer(fb);

    return outputTexture;
  }

  private createRenderTarget(size: { width: number; height: number }): WebGLTexture {
    const gl = this.gl!;
    const texture = gl.createTexture()!;
    webglTracker.trackCreate("textures", "grading");
    gl.bindTexture(gl.TEXTURE_2D, texture);

    const internalFormat = this.config.enableFloatTextures ? gl.RGBA16F : gl.RGBA;
    const type = this.config.enableFloatTextures ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE;

    gl.texImage2D(gl.TEXTURE_2D, 0, internalFormat, size.width, size.height, 0, gl.RGBA, type, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    return texture;
  }

  private setupVertexAttributes(shader: ShaderProgram): void {
    const gl = this.gl!;
    const posLoc = gl.getAttribLocation(shader.program, "a_position");
    if (posLoc >= 0) {
      gl.bindBuffer(gl.ARRAY_BUFFER, this.quadBuffer);
      gl.enableVertexAttribArray(posLoc);
      gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);
    }
    const texCoordLoc = gl.getAttribLocation(shader.program, "a_texCoord");
    if (texCoordLoc >= 0) {
      gl.bindBuffer(gl.ARRAY_BUFFER, this.texCoordBuffer);
      gl.enableVertexAttribArray(texCoordLoc);
      gl.vertexAttribPointer(texCoordLoc, 2, gl.FLOAT, false, 0, 0);
    }
  }

  dispose(): void {
    if (!this.gl) return;
    for (const shader of this.shaders.values()) {
      this.gl.deleteProgram(shader.program);
    }
    this.shaders.clear();
    if (this.quadBuffer) this.gl.deleteBuffer(this.quadBuffer);
    if (this.texCoordBuffer) this.gl.deleteBuffer(this.texCoordBuffer);
    this.initialized = false;
  }
}

let gradingEngineInstance: ColorGradingEngine | null = null;

export function createGradingEngine(config?: Partial<GradingEngineConfig>): ColorGradingEngine {
  if (!gradingEngineInstance) {
    gradingEngineInstance = new ColorGradingEngine(config);
  }
  return gradingEngineInstance;
}

export async function initializeGradingEngine(
  canvas?: HTMLCanvasElement,
  config?: Partial<GradingEngineConfig>
): Promise<boolean> {
  const engine = createGradingEngine(config);
  return engine.initialize(canvas);
}