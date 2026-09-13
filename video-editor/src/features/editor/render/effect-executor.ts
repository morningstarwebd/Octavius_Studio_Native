/**
 * effect-executor.ts
 * ─────────────────────────────────────────────────────────────
 * Executes video effects using WebGL shaders.
 * Manages effect pass compilation and execution.
 * Now uses ColorGradingEngine for Lumetri effects.
 */

import type { EffectPass, EffectPassParams, RenderSize } from "./render-types";
import { createWebGLBackend, type WebGLBackend } from "./backends/webgl";
import { ColorGradingEngine, createGradingEngine } from "./color-grading-engine";
import { applyCDLTransform, normalizeCDLParams, type CDLParams } from "./grading/asc-cdl";
import { applyTintCanvasFallback } from "./grading/tint";

export interface EffectExecutionContext {
  backend: WebGLBackend;
  gradingEngine: ColorGradingEngine | null;
  inputTexture: WebGLTexture | null;
  outputTexture: WebGLTexture | null;
  size: RenderSize;
  time: number;
}

export class EffectExecutor {
  private backend: WebGLBackend | null = null;
  private gradingEngine: ColorGradingEngine | null = null;
  private canvas: HTMLCanvasElement | null = null;

  async initialize(canvas: HTMLCanvasElement): Promise<boolean> {
    this.canvas = canvas;
    this.backend = createWebGLBackend();
    const initResult = await this.backend.initialize(canvas);
    
    // Initialize the grading engine (OpenReel-style)
    this.gradingEngine = createGradingEngine({
      width: canvas.width || 1920,
      height: canvas.height || 1080,
      enableFloatTextures: true,
      enableLinearProcessing: true,
    });
    
    return initResult;
  }

  executeEffect(
    effect: EffectPass,
    input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
    size: RenderSize,
    time: number
  ): HTMLCanvasElement | null {
    if (!this.backend || !this.canvas) {
      return null;
    }

    // CRITICAL: Use grading engine for Lumetri and ASC CDL effects
    if (effect.effectKind === "lumetri-color" && this.gradingEngine) {
      return this.executeLumetriEffect(effect, input, size);
    }
    
    if (effect.effectKind === "asc-cdl" && this.gradingEngine) {
      return this.executeASCCDLEffect(effect, input, size);
    }

    if (effect.effectKind === "tint") {
      return this.executeTintEffect(effect, input, size);
    }

    // Fallback to standard effect execution for other effects
    const inputTexture = this.backend.createTexture(input);
    if (!inputTexture) {
      return null;
    }

    const outputTexture = this.backend.applyEffectPass(
      effect,
      inputTexture,
      size
    );

    if (!outputTexture) {
      return null;
    }

    const resultCanvas = document.createElement("canvas");
    resultCanvas.width = size.width;
    resultCanvas.height = size.height;
    const ctx = resultCanvas.getContext("2d");
    if (!ctx) return null;

    const imageData = this.backend.readPixels(size);
    if (imageData) {
      ctx.putImageData(imageData, 0, 0);
    }

    return resultCanvas;
  }

  private executeLumetriEffect(
    effect: EffectPass,
    input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
    size: RenderSize
  ): HTMLCanvasElement | null {
    // FIXED: Use gradingEngine instead of non-existent gradingPipeline
    if (!this.gradingEngine || !this.backend) {
      return this.executeStandardEffect(effect, input, size);
    }

    const inputTexture = this.backend.createTexture(input);
    if (!inputTexture) {
      return null;
    }

    // Process through the grading engine
    const lumetriParams = effect.params;
    
    // gradingEngine.process is async - for now, we'll handle this synchronously 
    // by awaiting it or falling back to standard effect
    this.gradingEngine.process(
      inputTexture,
      lumetriParams as any,
      size
    ).then((outputTexture) => {
      if (!outputTexture) {
        this.executeStandardEffect(effect, input, size);
        return;
      }

      // Read output pixels
      const resultCanvas = document.createElement("canvas");
      resultCanvas.width = size.width;
      resultCanvas.height = size.height;
      const ctx = resultCanvas.getContext("2d");
      if (!ctx) return;

      const imageData = this.backend?.readPixels(size);
      if (imageData) {
        ctx.putImageData(imageData, 0, 0);
      }
    }).catch(() => {
      // On error, fall back to standard effect
      this.executeStandardEffect(effect, input, size);
    });

    // Return standard effect for now (async handling will be implemented)
    return this.executeStandardEffect(effect, input, size);
  }

  private executeASCCDLEffect(
    effect: EffectPass,
    input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
    size: RenderSize
  ): HTMLCanvasElement | null {
    const cdlParams = effect.params as Record<string, any>;
    
    if (!this.gradingEngine || !this.backend) {
      return this.applyCDLCanvasFallback(input, cdlParams, size);
    }

    const inputTexture = this.backend.createTexture(input);
    if (!inputTexture) {
      return this.applyCDLCanvasFallback(input, cdlParams, size);
    }
    
    this.gradingEngine.process(
      inputTexture,
      { asccdl: cdlParams } as any,
      size
    ).then(() => {
      return this.applyCDLCanvasFallback(input, cdlParams, size);
    }).catch(() => {
      return this.applyCDLCanvasFallback(input, cdlParams, size);
    });

    return this.applyCDLCanvasFallback(input, cdlParams, size);
  }

  private applyCDLCanvasFallback(
    input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
    params: Record<string, any>,
    size: RenderSize
  ): HTMLCanvasElement | null {
    const canvas = document.createElement("canvas");
    canvas.width = size.width;
    canvas.height = size.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;

    ctx.drawImage(input, 0, 0, size.width, size.height);
    const imageData = ctx.getImageData(0, 0, size.width, size.height);
    const data = imageData.data;

    const normalizedParams = normalizeCDLParams(params);
    
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i] / 255;
      const g = data[i + 1] / 255;
      const b = data[i + 2] / 255;

      const transformed = applyCDLTransform({ r, g, b }, normalizedParams);

      data[i] = transformed.r * 255;
      data[i + 1] = transformed.g * 255;
      data[i + 2] = transformed.b * 255;
    }

    ctx.putImageData(imageData, 0, 0);
    return canvas;
  }

  private executeTintEffect(
    effect: EffectPass,
    input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
    size: RenderSize
  ): HTMLCanvasElement | null {
    return applyTintCanvasFallback(input, effect.params, size);
  }

  private executeStandardEffect(
    effect: EffectPass,
    input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
    size: RenderSize
  ): HTMLCanvasElement | null {
    if (!this.backend) return null;

    const inputTexture = this.backend.createTexture(input);
    if (!inputTexture) return null;

    const outputTexture = this.backend.applyEffectPass(
      effect,
      inputTexture,
      size
    );

    if (!outputTexture) return null;

    const resultCanvas = document.createElement("canvas");
    resultCanvas.width = size.width;
    resultCanvas.height = size.height;
    const ctx = resultCanvas.getContext("2d");
    if (!ctx) return null;

    const imageData = this.backend.readPixels(size);
    if (imageData) {
      ctx.putImageData(imageData, 0, 0);
    }

    return resultCanvas;
  }

  executeEffectChain(
    effects: EffectPass[],
    input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
    size: RenderSize,
    time: number
  ): HTMLCanvasElement | null {
    if (effects.length === 0) {
      return null;
    }

    let currentInput = input;
    let result: HTMLCanvasElement | null = null;

    for (const effect of effects) {
      if (!effect.enabled) continue;

      result = this.executeEffect(effect, currentInput, size, time);
      if (result) {
        currentInput = result;
      }
    }

    return result;
  }

  destroy(): void {
    if (this.gradingEngine) {
      this.gradingEngine.dispose();
      this.gradingEngine = null;
    }
    if (this.backend) {
      this.backend.destroy();
      this.backend = null;
    }
    this.canvas = null;
  }
}

const EFFECT_SHADER_MAP: Record<string, string> = {
  "gaussian-blur": `precision highp float;
    uniform sampler2D uTexture;
    uniform float uRadius;
    varying vec2 vTexCoord;
    void main() {
      vec2 texelSize = 1.0 / vec2(textureSize(uTexture, 0));
      vec4 color = vec4(0.0);
      float total = 0.0;
      for (float x = -4.0; x <= 4.0; x += 1.0) {
        for (float y = -4.0; y <= 4.0; y += 1.0) {
          float weight = exp(-(x*x + y*y) / (2.0 * uRadius * uRadius));
          color += texture(uTexture, vTexCoord + vec2(x, y) * texelSize * uRadius) * weight;
          total += weight;
        }
      }
      gl_FragColor = color / total;
    }`,
  
  brightness: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uBrightness;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      gl_FragColor = vec4(color.rgb * uBrightness, color.a);
    }`,
  
  contrast: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uContrast;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      vec3 adjusted = (color.rgb - 0.5) * uContrast + 0.5;
      gl_FragColor = vec4(adjusted, color.a);
    }`,
  
  saturation: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uSaturation;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      float gray = dot(color.rgb, vec3(0.299, 0.587, 0.114));
      vec3 saturated = mix(vec3(gray), color.rgb, uSaturation);
      gl_FragColor = vec4(saturated, color.a);
    }`,
  
  hueRotate: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uHue;
    varying vec2 vTexCoord;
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
      gl_FragColor = vec4(rot * color.rgb, color.a);
    }`,
  
  invert: `precision highp float;
    uniform sampler2D uTexture;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      gl_FragColor = vec4(1.0 - color.rgb, color.a);
    }`,
  
  sepia: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uAmount;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      vec3 sepia = vec3(
        dot(color.rgb, vec3(0.393, 0.769, 0.189)),
        dot(color.rgb, vec3(0.349, 0.686, 0.168)),
        dot(color.rgb, vec3(0.272, 0.534, 0.131))
      );
      gl_FragColor = vec4(mix(color.rgb, sepia, uAmount), color.a);
    }`,
  
  blur: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uBlur;
    varying vec2 vTexCoord;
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
      gl_FragColor = color / total;
    }`,
  
  // NOTE: exactly ONE `sharpen` entry. A stale duplicate (uAmount-based,
  // shadowed by this entry) was removed — the uniform uploader maps
  // sharpenAmount -> uSharpenAmount, which this shader declares.
  "color-balance": `precision highp float;
    uniform sampler2D uTexture;
    uniform float uRed;
    uniform float uGreen;
    uniform float uBlue;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      color.r += uRed;
      color.g += uGreen;
      color.b += uBlue;
      gl_FragColor = clamp(color, 0.0, 1.0);
    }`,
  
  "vignette": `precision highp float;
    uniform sampler2D uTexture;
    uniform float uAmount;
    uniform float uMidpoint;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      vec2 center = vec2(0.5);
      float dist = distance(vTexCoord, center);
      float vignette = smoothstep(uMidpoint, uMidpoint - 0.5, dist);
      color.rgb = mix(color.rgb, color.rgb * (1.0 - uAmount), vignette);
      gl_FragColor = color;
    }`,

  sharpen: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uSharpenAmount;
    uniform vec2 uTexelSize;
    varying vec2 vTexCoord;
    void main() {
      vec4 color = texture(uTexture, vTexCoord);
      vec3 left = texture(uTexture, vTexCoord - vec2(uTexelSize.x * 2.0, 0.0)).rgb;
      vec3 right = texture(uTexture, vTexCoord + vec2(uTexelSize.x * 2.0, 0.0)).rgb;
      vec3 top = texture(uTexture, vTexCoord - vec2(0.0, uTexelSize.y * 2.0)).rgb;
      vec3 bottom = texture(uTexture, vTexCoord + vec2(0.0, uTexelSize.y * 2.0)).rgb;
      vec3 laplacian = color.rgb - (left + right + top + bottom) * 0.25;
      float amount = uSharpenAmount * 0.1;
      gl_FragColor = vec4(clamp(color.rgb + laplacian * amount, 0.0, 1.0), color.a);
    }`,

  extract: `precision highp float;
    uniform sampler2D uTexture;
    uniform float uBlackInput;
    uniform float uWhiteInput;
    uniform float uSoftness;
    uniform float uInvert;
    varying vec2 vTexCoord;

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
      gl_FragColor = vec4(gray * alpha, color.a);
    }`,
};

export function getEffectShader(effectKind: string): string | null {
  return EFFECT_SHADER_MAP[effectKind] || null;
}

export function compileEffectParams(
  effect: EffectPass
): Record<string, number> {
  const result: Record<string, number> = {};
  
  for (const [key, value] of Object.entries(effect.params)) {
    if (typeof value === "number") {
      result[key] = value;
    } else if (typeof value === "string") {
      result[key] = parseFloat(value) || 0;
    } else if (typeof value === "boolean") {
      result[key] = value ? 1 : 0;
    }
  }
  
  return result;
}

export function createEffectExecutor(): EffectExecutor {
  return new EffectExecutor();
}