/**
 * shader-snippets.ts
 * ─────────────────────────────────────────────────────────────
 * GLSL shader code fragments for consistent math across implementations.
 * All snippets are WebGL1-compatible for maximum portability.
 * 
 * IMPORTANT: This file contains ONLY GLSL string generators.
 * Business logic lives in other modules (opponent-wheel.ts, tonal-masks.ts, etc.)
 */

import { getOpponentWheelGLSL } from './opponent-wheel';
import { getTonalMasksGLSL } from './tonal-masks';
import { getHSLMaskGLSL } from './hsl-secondary';
import { getVignetteGLSL } from './vignette';

/**
 * Generate all grading shader snippets combined.
 * Use this as the base for custom grading shaders.
 */
export function getAllGradingSnippets(): string {
  return `
${getPrecisionDirective()}

// ============================================================================
// CANONICAL GRADING SHADER SNIPPETS
// WebGL1-compatible, precision-safe, portable
// ============================================================================

${getColorConversionGLSL()}

${getOpponentWheelGLSL()}

${getTonalMasksGLSL()}

${getHSLMaskGLSL()}

${getVignetteGLSL()}

// ============================================================================
// HELPER FUNCTIONS
// ============================================================================

// Rec.709 luma (canonical for video grading)
float getLuma(vec3 color) {
  return dot(color, vec3(0.2126, 0.7152, 0.0722));
}

// Apply color wheel with luma-preserving chroma bias
vec3 applyColorWheel(vec3 color, vec3 shadowBias, vec3 midtoneBias, vec3 highlightBias) {
  float Y = getLuma(color);
  vec3 C = color - vec3(Y);
  
  vec3 weights = computeTonalWeights(Y);
  
  vec3 totalBias = weights.x * shadowBias + weights.y * midtoneBias + weights.z * highlightBias;
  vec3 C2 = C + totalBias;
  
  return clamp(vec3(Y) + C2, 0.0, 1.0);
}

// Apply saturation (0 = grayscale, 1 = normal, 2 = 2x)
vec3 applySaturation(vec3 color, float sat) {
  float Y = getLuma(color);
  vec3 chroma = color - vec3(Y);
  return vec3(Y) + chroma * sat;
}

// Apply contrast around middle gray
vec3 applyContrast(vec3 color, float contrast) {
  return (color - 0.5) * contrast + 0.5;
}

// Apply exposure (multiplicative)
vec3 applyExposure(vec3 color, float exposure) {
  return color * pow(2.0, exposure);
}

// Soft clip to prevent harsh clipping
vec3 softClip(vec3 color) {
  // Soft knee function
  vec3 high = step(0.999, color) * (1.0 - (1.0 - color) / (1.0 - 0.999));
  return mix(color, high, step(0.999, color));
}
`;
}

/**
 * Get precision directive (use in all shaders)
 */
export function getPrecisionDirective(): string {
  return `precision highp float;`;
}

/**
 * Color conversion GLSL snippets
 */
export function getColorConversionGLSL(): string {
  return `
    // RGB to HSL
    vec3 rgb2hsl(vec3 c) {
      float maxC = max(max(c.r, c.g), c.b);
      float minC = min(min(c.r, c.g), c.b);
      float l = (maxC + minC) * 0.5;
      if (maxC == minC) return vec3(0.0, 0.0, l);
      float d = maxC - minC;
      float s = l > 0.5 ? d / (2.0 - maxC - minC) : d / (maxC + minC);
      float h;
      if (maxC == c.r) h = (c.g - c.b) / d + (c.g < c.b ? 6.0 : 0.0);
      else if (maxC == c.g) h = (c.b - c.r) / d + 2.0;
      else h = (c.r - c.g) / d + 4.0;
      return vec3(h / 6.0, s, l);
    }
    
    // HSL to RGB
    float hue2rgb(float p, float q, float t) {
      if (t < 0.0) t += 1.0;
      if (t > 1.0) t -= 1.0;
      if (t < 1.0/6.0) return p + (q - p) * 6.0 * t;
      if (t < 1.0/2.0) return q;
      if (t < 2.0/3.0) return p + (q - p) * (2.0/3.0 - t) * 6.0;
      return p;
    }
    
    vec3 hsl2rgb(vec3 c) {
      if (c.y == 0.0) return vec3(c.z);
      float q = c.z < 0.5 ? c.z * (1.0 + c.y) : c.z + c.y - c.z * c.y;
      float p = 2.0 * c.z - q;
      return vec3(
        hue2rgb(p, q, c.x + 1.0/3.0),
        hue2rgb(p, q, c.x),
        hue2rgb(p, q, c.x - 1.0/3.0)
      );
    }
    
    // sRGB to Linear
    vec3 sRGBToLinear(vec3 c) {
      vec3 result;
      result.r = c.r <= 0.04045 ? c.r / 12.92 : pow((c.r + 0.055) / 1.055, 2.4);
      result.g = c.g <= 0.04045 ? c.g / 12.92 : pow((c.g + 0.055) / 1.055, 2.4);
      result.b = c.b <= 0.04045 ? c.b / 12.92 : pow((c.b + 0.055) / 1.055, 2.4);
      return result;
    }
    
    // Linear to sRGB
    vec3 linearToSRGB(vec3 c) {
      vec3 result;
      result.r = c.r <= 0.0031308 ? c.r * 12.92 : 1.055 * pow(c.r, 1.0/2.4) - 0.055;
      result.g = c.g <= 0.0031308 ? c.g * 12.92 : 1.055 * pow(c.g, 1.0/2.4) - 0.055;
      result.b = c.b <= 0.0031308 ? c.b * 12.92 : 1.055 * pow(c.b, 1.0/2.4) - 0.055;
      return result;
    }
  `;
}

/**
 * Get vertex shader template for fullscreen quad
 */
export function getVertexShader(): string {
  return `
precision highp float;
attribute vec2 a_position;
attribute vec2 a_texCoord;
varying vec2 v_texCoord;
void main() {
  gl_Position = vec4(a_position, 0.0, 1.0);
  v_texCoord = vec2(a_texCoord.x, 1.0 - a_texCoord.y);
}
`;
}

/**
 * Create uniform declarations for all grading parameters
 * Use this to generate uniform list for shader compilation
 */
export function getGradingUniformDeclarations(): string {
  return `
    // Basic Correction
    uniform float u_temperature;
    uniform float u_tint;
    uniform float u_saturation;
    uniform float u_exposure;
    uniform float u_contrast;
    uniform float u_highlights;
    uniform float u_shadows;
    uniform float u_whites;
    uniform float u_blacks;
    
    // Color Wheels
    uniform vec3 u_shadowsBias;
    uniform vec3 u_midtonesBias;
    uniform vec3 u_highlightsBias;
    
    // Creative Tint
    uniform vec3 u_shadowTint;
    uniform vec3 u_highlightTint;
    uniform float u_tintBalance;
    
    // HSL Secondary
    uniform float u_hslEnabled;
    uniform vec2 u_hueRange;
    uniform vec2 u_saturationRange;
    uniform vec2 u_lumaRange;
    uniform float u_hslFeather;
    uniform float u_hslInvert;
    uniform vec3 u_hslCorrection;
    
    // Vignette
    uniform float u_vignetteEnabled;
    uniform float u_vignetteAmount;
    uniform float u_vignetteMidpoint;
    uniform float u_vignetteRoundness;
    uniform float u_vignetteFeather;
    
    // Texture
    uniform sampler2D u_texture;
    uniform vec2 u_texelSize;
    
    // Canvas
    uniform float u_aspectRatio;
  `;
}

/**
 * Get snippet by module name
 */
export function getSnippet(module: 'opponent-wheel' | 'tonal-masks' | 'hsl-secondary' | 'vignette' | 'color-conversion' | 'all'): string {
  switch (module) {
    case 'opponent-wheel':
      return getOpponentWheelGLSL();
    case 'tonal-masks':
      return getTonalMasksGLSL();
    case 'hsl-secondary':
      return getHSLMaskGLSL();
    case 'vignette':
      return getVignetteGLSL();
    case 'color-conversion':
      return getColorConversionGLSL();
    case 'all':
      return getAllGradingSnippets();
    default:
      return '';
  }
}