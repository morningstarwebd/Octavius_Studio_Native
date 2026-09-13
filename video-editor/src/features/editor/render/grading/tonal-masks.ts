/**
 * tonal-masks.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical tonal weight generation for color wheels.
 * Uses soft overlapping masks (not hard regions).
 * 
 * This is the single source of truth for tonal weighting.
 * All implementations MUST use this for consistent shadow/midtone/highlight weights.
 */

export interface TonalWeights {
  shadow: number;    // 0-1, affects dark areas
  midtone: number;   // 0-1, affects mid-range
  highlight: number; // 0-1, affects bright areas
}

/**
 * Compute tonal weights using smooth overlapping windows.
 * This produces Premiere-accurate tonal separation.
 * 
 * @param luma - Luminance value (0-1, typically Rec.709)
 * @returns Normalized weights that sum to ~1
 */
export function computeTonalWeights(luma: number): TonalWeights {
  // Shadow: 0.0-0.45, fades 0.25-0.45
  // Highlight: 0.55-1.0, starts 0.55-0.75
  // Midtone: the overlap region
  
  const shadow = 1.0 - smoothstep(0.25, 0.45, luma);
  const highlight = smoothstep(0.55, 0.75, luma);
  const midtone = 1.0 - shadow - highlight;
  
  // Normalize to prevent weight explosion
  const weightSum = shadow + midtone + highlight + 1e-6;
  const norm = 1.0 / weightSum;
  
  return {
    shadow: shadow * norm,
    midtone: midtone * norm,
    highlight: highlight * norm
  };
}

/**
 * Smoothstep helper - same as GLSL smoothstep
 */
function smoothstep(edge0: number, edge1: number, x: number): number {
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

/**
 * Compute simplified tonal weight (no normalization)
 * Use when you need raw weights for custom blending
 */
export function computeRawTonalWeights(luma: number): TonalWeights {
  return {
    shadow: 1.0 - smoothstep(0.25, 0.45, luma),
    midtone: 1.0 - (1.0 - smoothstep(0.25, 0.45, luma)) - smoothstep(0.55, 0.75, luma),
    highlight: smoothstep(0.55, 0.75, luma)
  };
}

/**
 * Compute tonal weight with custom curve parameters.
 * Use this for advanced control over tonal boundaries.
 */
export function computeCustomTonalWeights(
  luma: number,
  shadowEnd: number = 0.45,
  shadowFade: number = 0.2,
  highlightStart: number = 0.55,
  highlightFade: number = 0.2
): TonalWeights {
  const shadowFadeEnd = shadowEnd - shadowFade;
  const highlightFadeEnd = highlightStart + highlightFade;
  
  const shadow = 1.0 - smoothstep(shadowFadeEnd, shadowEnd, luma);
  const highlight = smoothstep(highlightStart, highlightFadeEnd, luma);
  const midtone = 1.0 - shadow - highlight;
  
  const weightSum = shadow + midtone + highlight + 1e-6;
  const norm = 1.0 / weightSum;
  
  return {
    shadow: shadow * norm,
    midtone: midtone * norm,
    highlight: highlight * norm
  };
}

/**
 * Generate GLSL snippet for tonal weights.
 * Use this in shaders for consistent math.
 */
export function getTonalMasksGLSL(): string {
  return `
    // Canonical tonal mask computation
    // Returns normalized shadow/midtone/highlight weights
    
    vec3 computeTonalWeights(float luma) {
      float shadow = 1.0 - smoothstep(0.25, 0.45, luma);
      float highlight = smoothstep(0.55, 0.75, luma);
      float midtone = 1.0 - shadow - highlight;
      
      // Normalize to prevent weight explosion
      float weightSum = shadow + midtone + highlight + 1e-6;
      float invSum = 1.0 / weightSum;
      
      return vec3(shadow * invSum, midtone * invSum, highlight * invSum);
    }
    
    // Raw weights (no normalization) - use for custom blending
    vec3 computeRawTonalWeights(float luma) {
      return vec3(
        1.0 - smoothstep(0.25, 0.45, luma),
        1.0 - (1.0 - smoothstep(0.25, 0.45, luma)) - smoothstep(0.55, 0.75, luma),
        smoothstep(0.55, 0.75, luma)
      );
    }
  `;
}

/**
 * Apply tonal weights to RGB color with chroma bias.
 * This is the canonical way to apply color wheel adjustments.
 * 
 * @param color - Input RGB (0-1)
 * @param weights - Tonal weights from computeTonalWeights()
 * @param shadowsBias - Shadow wheel RGB bias (-1 to 1)
 * @param midtonesBias - Midtone wheel RGB bias (-1 to 1)
 * @param highlightsBias - Highlight wheel RGB bias (-1 to 1)
 * @returns Adjusted RGB
 */
export function applyTonalGrading(
  color: { r: number; g: number; b: number },
  weights: TonalWeights,
  shadowsBias: { r: number; g: number; b: number },
  midtonesBias: { r: number; g: number; b: number },
  highlightsBias: { r: number; g: number; b: number }
): { r: number; g: number; b: number } {
  // Compute luma (Rec.709)
  const luma = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
  
  // Chroma decomposition: C = RGB - Y
  const chroma = {
    r: color.r - luma,
    g: color.g - luma,
    b: color.b - luma
  };
  
  // Apply weighted chroma bias
  const biasedChroma = {
    r: chroma.r + weights.shadow * shadowsBias.r + weights.midtone * midtonesBias.r + weights.highlight * highlightsBias.r,
    g: chroma.g + weights.shadow * shadowsBias.g + weights.midtone * midtonesBias.g + weights.highlight * highlightsBias.g,
    b: chroma.b + weights.shadow * shadowsBias.b + weights.midtone * midtonesBias.b + weights.highlight * highlightsBias.b
  };
  
  // Recombine: RGB = Y + C'
  return {
    r: Math.max(0, Math.min(1, luma + biasedChroma.r)),
    g: Math.max(0, Math.min(1, luma + biasedChroma.g)),
    b: Math.max(0, Math.min(1, luma + biasedChroma.b))
  };
}