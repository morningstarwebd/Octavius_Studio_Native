/**
 * Color Grading Pipeline
 * 
 * Single authoritative pipeline for color grading.
 * Replaces CSS filter approximations with real GPU grading.
 */

import { type LumetriColorParams } from "../engine/lumetri-types";

// Tolerant hex parser for the Colored mask preview. Accepts the
// same formats the eyedropper produces (#rgb, #rrggbb, rgb()).
// Falls back to a vivid magenta so the preview is always visible.
function parseHexColorSafe(
  input: string | null | undefined,
): { r: number; g: number; b: number } {
  if (!input || typeof input !== "string") return { r: 1, g: 0, b: 1 };
  const s = input.trim();
  if (s.startsWith("#")) {
    let hex = s.slice(1);
    if (hex.length === 3) {
      hex = hex
        .split("")
        .map((c) => c + c)
        .join("");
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

export interface GradingPipelineConfig {
  enableFloatTextures: boolean;
  enableLinearProcessing: boolean;
  enableMultiPass: boolean;
}

export class ColorGradingPipeline {
  private gl: WebGL2RenderingContext | null = null;
  private programs: Map<string, WebGLProgram> = new Map();
  private framebuffers: Map<string, WebGLFramebuffer> = new Map();
  private textures: Map<string, WebGLTexture> = new Map();
  private config: GradingPipelineConfig;

  constructor(config: Partial<GradingPipelineConfig> = {}) {
    this.config = {
      enableFloatTextures: config.enableFloatTextures ?? true,
      enableLinearProcessing: config.enableLinearProcessing ?? true,
      enableMultiPass: config.enableMultiPass ?? true,
    };
  }

  initialize(gl: WebGL2RenderingContext): boolean {
    this.gl = gl;
    
    // Enable float extensions
    if (this.config.enableFloatTextures) {
      gl.getExtension("EXT_color_buffer_float");
      gl.getExtension("OES_texture_float_linear");
    }
    
    return true;
  }

  /**
   * Main processing pipeline - processes input texture through all grading modules
   * Returns the final output texture
   */
  process(
    inputTexture: WebGLTexture,
    params: LumetriColorParams,
    size: { width: number; height: number }
  ): WebGLTexture | null {
    if (!this.gl) return null;
    
    let currentTexture = inputTexture;
    let previousTexture: WebGLTexture | null = null;

    try {
      // === PHASE 1: Linearization (if enabled)
      if (this.config.enableLinearProcessing) {
        currentTexture = this.applyLinearization(currentTexture, size);
      }

      // === PHASE 2: Basic Correction (exposure, contrast, etc.)
      if (params.basicCorrection?.enabled !== false) {
        currentTexture = this.applyBasicCorrection(currentTexture, params.basicCorrection, size);
      }

      // === PHASE 3: Color Wheels
      if (params.colorWheelsAndMatch?.enabled !== false) {
        currentTexture = this.applyColorWheels(currentTexture, params.colorWheelsAndMatch, size);
      }

      // === PHASE 4: Curves
      if (params.curves?.enabled !== false) {
        currentTexture = this.applyCurves(currentTexture, params.curves, size);
      }

      // === PHASE 5: HSL Secondary
      if (params.hslSecondary?.enabled !== false) {
        currentTexture = this.applyHSLSecondary(currentTexture, params.hslSecondary, size);
      }

      // === PHASE 6: Vignette
      if (params.vignette?.enabled !== false) {
        currentTexture = this.applyVignette(currentTexture, params.vignette, size);
      }

      // === PHASE 7: Gamma (output encoding)
      if (this.config.enableLinearProcessing) {
        currentTexture = this.applyGammaEncoding(currentTexture, size);
      }

      return currentTexture;
    } catch (error) {
      console.error("ColorGradingPipeline: Error processing", error);
      return inputTexture;
    }
  }

  /**
   * Convert RGB to linear space (gamma decoding)
   */
  private applyLinearization(texture: WebGLTexture, size: { width: number; height: number }): WebGLTexture {
    // For now, pass through - full implementation would use proper OETF
    return texture;
  }

  /**
   * Convert linear to gamma (gamma encoding)
   */
  private applyGammaEncoding(texture: WebGLTexture, size: { width: number; height: number }): WebGLTexture {
    // For now, pass through - full implementation would use proper EOTF
    return texture;
  }

  /**
   * Basic Correction: exposure, contrast, highlights, shadows, etc.
   */
  private applyBasicCorrection(
    texture: WebGLTexture,
    basicCorrection: LumetriColorParams["basicCorrection"],
    size: { width: number; height: number }
  ): WebGLTexture {
    if (!this.gl) return texture;
    
    const target = this.createRenderTarget(size);
    if (!target) return texture;

    const program = this.getProgram("basic-correction");
    if (!program) return texture;

    const gl = this.gl;
    gl.useProgram(program);
    
    // Set exposure
    const loc = gl.getUniformLocation(program, "u_exposure");
    if (loc) gl.uniform1f(loc, basicCorrection?.light?.exposure ?? 0);

    // Set contrast
    const contrastLoc = gl.getUniformLocation(program, "u_contrast");
    if (contrastLoc) gl.uniform1f(contrastLoc, 1 + (basicCorrection?.light?.contrast ?? 0) / 100);

    // Run pass
    this.drawPass(program, texture, target, size);

    return target;
  }

  /**
   * Color Wheels: shadows, midtones, highlights with per-channel adjustment
   */
  private applyColorWheels(
    texture: WebGLTexture,
    colorWheels: LumetriColorParams["colorWheelsAndMatch"],
    size: { width: number; height: number }
  ): WebGLTexture {
    if (!this.gl) return texture;
    
    const target = this.createRenderTarget(size);
    if (!target) return texture;

    const program = this.getProgram("color-wheels");
    if (!program) return texture;

    const gl = this.gl;
    gl.useProgram(program);

    // Set shadow wheel
    const shadowLoc = gl.getUniformLocation(program, "u_shadows");
    if (shadowLoc) {
      gl.uniform3f(
        shadowLoc,
        (colorWheels?.shadows?.r ?? 0) / 100,
        (colorWheels?.shadows?.g ?? 0) / 100,
        (colorWheels?.shadows?.b ?? 0) / 100
      );
    }

    // Set midtone wheel
    const midtoneLoc = gl.getUniformLocation(program, "u_midtones");
    if (midtoneLoc) {
      gl.uniform3f(
        midtoneLoc,
        (colorWheels?.midtones?.r ?? 0) / 100,
        (colorWheels?.midtones?.g ?? 0) / 100,
        (colorWheels?.midtones?.b ?? 0) / 100
      );
    }

    // Set highlight wheel
    const highlightLoc = gl.getUniformLocation(program, "u_highlights");
    if (highlightLoc) {
      gl.uniform3f(
        highlightLoc,
        (colorWheels?.highlights?.r ?? 0) / 100,
        (colorWheels?.highlights?.g ?? 0) / 100,
        (colorWheels?.highlights?.b ?? 0) / 100
      );
    }

    // Set amount sliders
    const shadowAmountLoc = gl.getUniformLocation(program, "u_shadowsAmount");
    if (shadowAmountLoc) gl.uniform1f(shadowAmountLoc, (colorWheels?.shadowsAmount ?? 0) / 100);

    const midtoneAmountLoc = gl.getUniformLocation(program, "u_midtonesAmount");
    if (midtoneAmountLoc) gl.uniform1f(midtoneAmountLoc, (colorWheels?.midtonesAmount ?? 0) / 100);

    const highlightAmountLoc = gl.getUniformLocation(program, "u_highlightsAmount");
    if (highlightAmountLoc) gl.uniform1f(highlightAmountLoc, (colorWheels?.highlightsAmount ?? 0) / 100);

    this.drawPass(program, texture, target, size);

    return target;
  }

  /**
   * Curves: RGB curve adjustment + Hue/Sat curves
   */
  private applyCurves(
    texture: WebGLTexture,
    curves: LumetriColorParams["curves"],
    size: { width: number; height: number }
  ): WebGLTexture {
    if (!this.gl) return texture;
    
    // Check for RGB curves (new structure: points array inside enabled object)
    const hasRgbCurves = (
      (curves?.rgbCurves?.master?.points?.length ?? 0) > 0 ||
      (curves?.rgbCurves?.red?.points?.length ?? 0) > 0 ||
      (curves?.rgbCurves?.green?.points?.length ?? 0) > 0 ||
      (curves?.rgbCurves?.blue?.points?.length ?? 0) > 0
    );
    
    // Check for Hue/Sat curves
    const hasHueSatCurves = (
      curves?.hueSatCurves?.enabled &&
      (
        (curves.hueSatCurves.hueVsSat?.points?.length ?? 0) > 0 ||
        (curves.hueSatCurves.hueVsHue?.points?.length ?? 0) > 0 ||
        (curves.hueSatCurves.hueVsLuma?.points?.length ?? 0) > 0 ||
        (curves.hueSatCurves.lumaVsSat?.points?.length ?? 0) > 0 ||
        (curves.hueSatCurves.satVsSat?.points?.length ?? 0) > 0
      )
    );
    
    // Skip if no curves defined
    if (!hasRgbCurves && !hasHueSatCurves) {
      return texture;
    }
    
    const target = this.createRenderTarget(size);
    if (!target) return texture;

    // Use combined curves program (or separate programs if needed)
    const program = this.getProgram("curves");
    if (!program) return texture;

    this.drawPass(program, texture, target, size);

    return target;
  }

  /**
   * HSL Secondary: hue/sat/luminance targeting
   */
  private applyHSLSecondary(
    texture: WebGLTexture,
    hslSecondary: LumetriColorParams["hslSecondary"],
    size: { width: number; height: number }
  ): WebGLTexture {
    if (!this.gl) return texture;
    
    const target = this.createRenderTarget(size);
    if (!target) return texture;

    const program = this.getProgram("lumetri-hsl-secondary");
    if (!program) return texture;

    const gl = this.gl;
    gl.useProgram(program);

    // Pass the resolution so the shader can do mask blur in pixel space
    gl.uniform2f(
      gl.getUniformLocation(program, "uResolution"),
      size.width,
      size.height,
    );

    // Set HSL key range
    const sel = hslSecondary?.selector;
    gl.uniform1f(gl.getUniformLocation(program, "uHueMin"), sel?.hueRange?.min ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uHueMax"), sel?.hueRange?.max ?? 360);
    gl.uniform1f(gl.getUniformLocation(program, "uSatMin"), sel?.saturationRange?.min ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uSatMax"), sel?.saturationRange?.max ?? 100);
    gl.uniform1f(gl.getUniformLocation(program, "uLumMin"), sel?.lumaRange?.min ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uLumMax"), sel?.lumaRange?.max ?? 100);

    // Refine controls (mask cleanup before correction)
    const refine = hslSecondary?.refine;
    gl.uniform1f(gl.getUniformLocation(program, "uDenoise"), refine?.denoise ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uBlur"), refine?.blur ?? 0);

    // Set corrections
    const corr = hslSecondary?.correction;
    gl.uniform3f(
      gl.getUniformLocation(program, "uCorrectionColor"),
      (corr?.color?.r ?? 0),
      (corr?.color?.g ?? 0),
      (corr?.color?.b ?? 0),
    );
    gl.uniform1f(gl.getUniformLocation(program, "uCorrectionTemp"), corr?.temperature ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uCorrectionTint"), corr?.tint ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uCorrectionContrast"), corr?.contrast ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uCorrectionSaturation"), corr?.saturation ?? 0);
    gl.uniform1f(gl.getUniformLocation(program, "uCorrectionSharpen"), corr?.sharpen ?? 0);
    gl.uniform1i(gl.getUniformLocation(program, "uShowMask"), corr?.showMask ? 1 : 0);
    gl.uniform1i(gl.getUniformLocation(program, "uInvertMask"), corr?.invertMask ? 1 : 0);
    // The UI exposes a Color/Gray dropdown for the mask preview;
    // default to "color" (0) when unset.
    gl.uniform1i(
      gl.getUniformLocation(program, "uColorOrGray"),
      corr?.colorOrGray === "colored"
        ? 2
        : corr?.colorOrGray === "gray"
          ? 1
          : 0,
    );
    // Pass the Set / Add key color through to the Colored preview
    // branch. We accept the same CSS colour string formats the
    // eyedropper produces (hex / rgb()) and fall back to a vivid
    // magenta so the preview is always visible.
    const gCorrKeyHex: string =
      typeof (corr as { setColor?: string })?.setColor === "string"
        ? ((corr as { setColor?: string }).setColor as string)
        : "";
    const gCorrKey = parseHexColorSafe(gCorrKeyHex);
    gl.uniform3f(
      gl.getUniformLocation(program, "uKeyColor"),
      gCorrKey.r,
      gCorrKey.g,
      gCorrKey.b,
    );

    this.drawPass(program, texture, target, size);

    return target;
  }

    /**
   * LUT: 3D look-up table application
   */
  private applyLUT(
    texture: WebGLTexture,
    lutData: { data?: Uint8Array; size?: number; intensity?: number },
    size: { width: number; height: number }
  ): WebGLTexture {
    if (!this.gl || !lutData?.data || !lutData.size) return texture;
    
    const target = this.createRenderTarget(size);
    if (!target) return texture;

    const program = this.getProgram("lumetri-lut");
    if (!program) return texture;

    const gl = this.gl;
    gl.useProgram(program);

    // Upload LUT as 2D texture (unpacked 3D)
    const lutTexture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, lutTexture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, lutData.size, lutData.size, 0, gl.RGBA, gl.UNSIGNED_BYTE, lutData.data);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    gl.uniform1i(gl.getUniformLocation(program, "uLUT"), 0);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, lutTexture);
    gl.uniform1f(gl.getUniformLocation(program, "uLUTSize"), lutData.size ?? 17);
    gl.uniform1f(gl.getUniformLocation(program, "uIntensity"), lutData.intensity ?? 1);
    gl.activeTexture(gl.TEXTURE0);

    this.drawPass(program, texture, target, size);
    gl.deleteTexture(lutTexture);

    return target;
  }

  /**
   * Vignette: edge darkening
   */
  private applyVignette(
    texture: WebGLTexture,
    vignette: LumetriColorParams["vignette"],
    size: { width: number; height: number }
  ): WebGLTexture {
    if (!this.gl || vignette?.amount === 0) return texture;
    
    const target = this.createRenderTarget(size);
    if (!target) return texture;

    const program = this.getProgram("vignette");
    if (!program) return texture;

    const gl = this.gl;
    gl.useProgram(program);

    const amountLoc = gl.getUniformLocation(program, "u_amount");
    const midpointLoc = gl.getUniformLocation(program, "u_midpoint");
    const roundnessLoc = gl.getUniformLocation(program, "u_roundness");
    const featherLoc = gl.getUniformLocation(program, "u_feather");

    if (amountLoc) gl.uniform1f(amountLoc, (vignette?.amount ?? 0) / 100);
    if (midpointLoc) gl.uniform1f(midpointLoc, (vignette?.midpoint ?? 50) / 100);
    if (roundnessLoc) gl.uniform1f(roundnessLoc, (vignette?.roundness ?? 0) / 100);
    if (featherLoc) gl.uniform1f(featherLoc, (vignette?.feather ?? 50) / 100);

    this.drawPass(program, texture, target, size);

    return target;
  }

  /**
   * Get or create shader program
   */
  private getProgram(name: string): WebGLProgram | null {
    if (this.programs.has(name)) {
      return this.programs.get(name)!;
    }
    
    // Create program if not cached - would need shader source
    return null;
  }

  /**
   * Create render target texture
   */
  private createRenderTarget(size: { width: number; height: number }): WebGLTexture | null {
    if (!this.gl) return null;
    
    const gl = this.gl;
    const texture = gl.createTexture();
    if (!texture) return null;

    gl.bindTexture(gl.TEXTURE_2D, texture);
    
    const internalFormat = this.config.enableFloatTextures ? gl.RGBA16F : gl.RGBA;
    const format = gl.RGBA;
    const type = this.config.enableFloatTextures ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE;
    
    gl.texImage2D(gl.TEXTURE_2D, 0, internalFormat, size.width, size.height, 0, format, type, null);
    
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    this.textures.set(`target-${Date.now()}`, texture);
    return texture;
  }

  /**
   * Draw a single pass
   */
  private drawPass(
    program: WebGLProgram,
    inputTexture: WebGLTexture,
    outputTexture: WebGLTexture,
    size: { width: number; height: number }
  ): void {
    if (!this.gl) return;
    
    const gl = this.gl;
    
    // Create framebuffer
    const fb = gl.createFramebuffer();
    if (!fb) return;
    
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, outputTexture, 0);
    
    gl.viewport(0, 0, size.width, size.height);
    gl.clearColor(0, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    
    // Bind input texture
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, inputTexture);
    gl.uniform1i(gl.getUniformLocation(program, "u_texture"), 0);
    
    // Draw
    gl.useProgram(program);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.deleteFramebuffer(fb);
  }

  /**
   * Clean up resources
   */
  destroy(): void {
    if (!this.gl) return;
    
    const gl = this.gl;
    
    for (const program of this.programs.values()) {
      gl.deleteProgram(program);
    }
    
    for (const texture of this.textures.values()) {
      gl.deleteTexture(texture);
    }
    
    for (const fb of this.framebuffers.values()) {
      gl.deleteFramebuffer(fb);
    }
    
    this.programs.clear();
    this.textures.clear();
    this.framebuffers.clear();
  }
}

/**
 * Create grading pipeline instance
 */
export function createColorGradingPipeline(
  config?: Partial<GradingPipelineConfig>
): ColorGradingPipeline {
  return new ColorGradingPipeline(config);
}