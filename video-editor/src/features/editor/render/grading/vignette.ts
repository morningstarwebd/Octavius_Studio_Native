/**
 * vignette.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical vignette mask computation.
 * Includes aspect correction, roundness shaping, and feather band.
 * 
 * This is the single source of truth for vignette math.
 */

export interface VignetteParams {
  amount: number;      // -100 to 100 (negative = lighten)
  midpoint: number;    // 0-100
  roundness: number;   // -100 to 100 (affects ellipse shape)
  feather: number;     // 0-100 (softens edge)
}

/**
 * Compute aspect-corrected distance from center.
 * This is critical for widescreen footage.
 * 
 * @param uv - Texture coordinates (0-1)
 * @param aspect - Aspect ratio (width/height), e.g., 1.78 for 16:9
 */
export function computeAspectCorrectedDistance(uv: { x: number; y: number }, aspect: number): number {
  // Convert to centered coordinates (-1 to 1)
  const cx = (uv.x - 0.5) * 2;
  const cy = (uv.y - 0.5) * 2;
  
  // Apply aspect correction to X
  const acx = cx * aspect;
  
  return Math.sqrt(acx * acx + cy * cy);
}

/**
 * Compute vignette mask with proper roundness and feather.
 * 
 * @param uv - Texture coordinates (0-1)
 * @param params - Vignette parameters
 * @param aspect - Aspect ratio (width/height)
 */
export function computeVignetteMask(
  uv: { x: number; y: number },
  params: VignetteParams,
  aspect: number = 1.0
): number {
  const { amount, midpoint, roundness, feather } = params;
  
  if (amount === 0) {
    return 1.0;
  }
  
  // Compute aspect-corrected distance
  const dist = computeAspectCorrectedDistance(uv, aspect);
  
  // Apply roundness (affects ellipse shape)
  // roundness: -100 = vertical oval, 0 = circle, 100 = horizontal oval
  // We model this as Y-axis scaling
  const roundnessFactor = 1.0 + (roundness / 100);
  const adjustedDist = dist / Math.sqrt(roundnessFactor);
  
  // Normalize midpoint and feather to 0-1 range
  const midNorm = midpoint / 100;
  const featherNorm = feather / 100;
  
  // Compute smooth edge band
  // Inner edge = midpoint, outer edge = midpoint + feather
  const innerEdge = midNorm;
  const outerEdge = Math.min(1.0, midNorm + featherNorm);
  
  // Smoothstep creates soft falloff
  const vignette = 1.0 - smoothstep(innerEdge, outerEdge, adjustedDist);
  
  return vignette;
}

/**
 * Apply vignette to RGB color.
 * 
 * @param color - Input RGB (0-1)
 * @param uv - Texture coordinates
 * @param params - Vignette parameters
 * @param aspect - Aspect ratio
 */
export function applyVignette(
  color: { r: number; g: number; b: number },
  uv: { x: number; y: number },
  params: VignetteParams,
  aspect: number = 1.0
): { r: number; g: number; b: number } {
  const mask = computeVignetteMask(uv, params, aspect);
  
  // amount: negative = lighten, positive = darken
  const normalizedAmount = params.amount / 100;
  
  // Mix based on amount direction
  let result: { r: number; g: number; b: number };
  
  if (normalizedAmount > 0) {
    // Darken: color * (1 - mask * amount)
    const darkenFactor = 1.0 - mask * normalizedAmount;
    result = {
      r: color.r * darkenFactor,
      g: color.g * darkenFactor,
      b: color.b * darkenFactor
    };
  } else {
    // Lighten: color + (1 - color) * mask * |amount|
    const lightenFactor = mask * Math.abs(normalizedAmount);
    result = {
      r: color.r + (1.0 - color.r) * lightenFactor,
      g: color.g + (1.0 - color.g) * lightenFactor,
      b: color.b + (1.0 - color.b) * lightenFactor
    };
  }
  
  return result;
}

/**
 * Smoothstep helper - same as GLSL smoothstep
 */
function smoothstep(edge0: number, edge1: number, x: number): number {
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

/**
 * Generate GLSL snippet for vignette computation.
 * Includes aspect correction and roundness.
 */
export function getVignetteGLSL(): string {
  return `
    // Canonical vignette with aspect correction, roundness, and feather
    
    float computeVignetteMask(vec2 uv, float amount, float midpoint, float roundness, float feather, float aspect) {
      if (amount == 0.0) return 1.0;
      
      // Aspect-corrected centered coordinates
      vec2 centered = uv * 2.0 - 1.0;
      centered.x *= aspect;
      
      // Apply roundness (Y-axis scale)
      float roundnessFactor = 1.0 + roundness;
      float dist = length(centered / vec2(1.0, roundnessFactor));
      
      // Normalize parameters
      float midNorm = midpoint;
      float featherNorm = feather;
      
      // Compute smooth falloff band
      float innerEdge = midNorm;
      float outerEdge = min(1.0, midNorm + featherNorm);
      float vignette = 1.0 - smoothstep(innerEdge, outerEdge, dist);
      
      return vignette;
    }
    
    vec3 applyVignette(vec3 color, vec2 uv, float amount, float midpoint, float roundness, float feather, float aspect) {
      float mask = computeVignetteMask(uv, amount, midpoint, roundness, feather, aspect);
      float normalizedAmount = amount;
      
      if (normalizedAmount > 0.0) {
        // Darken
        return color * (1.0 - mask * normalizedAmount);
      } else {
        // Lighten
        return color + (1.0 - color) * mask * abs(normalizedAmount);
      }
    }
  `;
}

/**
 * Create default vignette params
 */
export function createVignetteParams(partial?: Partial<VignetteParams>): VignetteParams {
  return {
    amount: partial?.amount ?? 0,
    midpoint: partial?.midpoint ?? 50,
    roundness: partial?.roundness ?? 0,
    feather: partial?.feather ?? 50
  };
}