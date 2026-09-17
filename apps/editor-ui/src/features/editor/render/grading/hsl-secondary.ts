/**
 * hsl-secondary.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical HSL secondary color selection.
 * Uses Rec.709 luma (not HSL luma) for better Premiere parity.
 * Soft feathering for natural transitions.
 * 
 * This is the single source of truth for HSL masking.
 */

export interface HSLSelectors {
  hueRange: { min: number; max: number };      // 0-360 degrees
  saturationRange: { min: number; max: number }; // 0-100 percent
  lumaRange: { min: number; max: number };       // 0-100 percent (Rec.709)
}

export interface HSLMaskResult {
  mask: number;         // 0-1, soft mask value
  hueMatch: boolean;    // Whether hue is in range
  satMatch: boolean;    // Whether saturation is in range
  lumaMatch: boolean;   // Whether luma is in range
}

/**
 * Convert RGB to HSL (standard algorithm)
 */
export function rgbToHSL(r: number, g: number, b: number): { h: number; s: number; l: number } {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  
  if (max === min) {
    return { h: 0, s: 0, l };
  }
  
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  
  let h: number;
  if (max === r) {
    h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
  } else if (max === g) {
    h = ((b - r) / d + 2) / 6;
  } else {
    h = ((r - g) / d + 4) / 6;
  }
  
  return { h: h * 360, s: s * 100, l: l * 100 };
}

/**
 * Convert HSL to RGB (standard algorithm)
 */
export function hslToRGB(h: number, s: number, l: number): { r: number; g: number; b: number } {
  h = h / 360;
  s = s / 100;
  l = l / 100;
  
  if (s === 0) {
    return { r: l, g: l, b: l };
  }
  
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  
  return {
    r: hueToRGB(p, q, h + 1/3),
    g: hueToRGB(p, q, h),
    b: hueToRGB(p, q, h - 1/3)
  };
}

function hueToRGB(p: number, q: number, t: number): number {
  if (t < 0) t += 1;
  if (t > 1) t -= 1;
  if (t < 1/6) return p + (q - p) * 6 * t;
  if (t < 1/2) return q;
  if (t < 2/3) return p + (q - p) * (2/3 - t) * 6;
  return p;
}

/**
 * Compute Rec.709 luma (the correct way for color grading).
 * NOT the same as HSL lightness.
 */
export function computeRec709Luma(color: { r: number; g: number; b: number }): number {
  return 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
}

/**
 * Compute HSL mask with soft feathering.
 * Uses circular hue interpolation for wraparound support.
 * 
 * @param color - RGB color (0-1)
 * @param selectors - HSL range selectors
 * @param feather - Feather amount (0-1), higher = softer edges
 * @param invert - Whether to invert the mask
 */
export function computeHSLMask(
  color: { r: number; g: number; b: number },
  selectors: HSLSelectors,
  feather: number = 0.1,
  invert: boolean = false
): HSLMaskResult {
  const hsl = rgbToHSL(color.r, color.g, color.b);
  const luma = computeRec709Luma(color);
  
  // Circular hue matching (handles 0/360 wraparound)
  const hueInRange = isHueInRange(hsl.h, selectors.hueRange.min, selectors.hueRange.max);
  const satInRange = isValueInRange(hsl.s, selectors.saturationRange.min, selectors.saturationRange.max);
  const lumaInRange = isValueInRange(luma * 100, selectors.lumaRange.min, selectors.lumaRange.max);
  
  // Compute individual soft masks using smoothstep for feathering
  const hueMask = featheredHueMatch(hsl.h, selectors.hueRange.min, selectors.hueRange.max, feather);
  const satMask = smoothstepSoft(
    selectors.saturationRange.min,
    selectors.saturationRange.max,
    hsl.s,
    feather * 50
  );
  const lumaMask = smoothstepSoft(
    selectors.lumaRange.min,
    selectors.lumaRange.max,
    luma * 100,
    feather * 50
  );
  
  // Combined mask (all must match)
  let mask = hueMask * satMask * lumaMask;
  
  if (invert) {
    mask = 1.0 - mask;
  }
  
  return {
    mask,
    hueMatch: hueInRange,
    satMatch: satInRange,
    lumaMatch: lumaInRange
  };
}

/**
 * Check if hue is in range (circular)
 */
function isHueInRange(hue: number, min: number, max: number): boolean {
  if (max >= min) {
    return hue >= min && hue <= max;
  }
  // Wraparound case (e.g., 340-20 means 340-360 OR 0-20)
  return hue >= min || hue <= max;
}

/**
 * Feathered hue match with smooth edges
 */
function featheredHueMatch(hue: number, min: number, max: number, feather: number): number {
  const range = max - min;
  if (range >= 360 - feather * 100) {
    return 1.0; // Full range
  }
  
  if (max >= min) {
    // Normal case
    const edgeDist = range * feather;
    const belowMin = smoothstep(min - edgeDist, min, hue);
    const aboveMax = smoothstep(max, max + edgeDist, hue);
    return Math.min(belowMin, 1.0 - aboveMax);
  } else {
    // Wraparound case
    const lower = isValueInRange(hue, 0, max) ? smoothstep(max - range * feather, max, hue) : 0;
    const upper = isValueInRange(hue, min, 360) ? smoothstep(min, min + range * feather, hue) : 0;
    return Math.max(lower, upper);
  }
}

/**
 * Soft range check with smoothstep
 */
function smoothstepSoft(min: number, max: number, value: number, feather: number): number {
  const edgeSize = (max - min) * feather;
  const belowMin = smoothstep(min - edgeSize, min, value);
  const aboveMax = smoothstep(max, max + edgeSize, value);
  return Math.min(belowMin, 1.0 - aboveMax);
}

function smoothstep(edge0: number, edge1: number, x: number): number {
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

function isValueInRange(value: number, min: number, max: number): boolean {
  return value >= min && value <= max;
}

/**
 * Generate GLSL snippet for HSL masking.
 * Uses Rec.709 luma internally.
 */
export function getHSLMaskGLSL(): string {
  return `
    // Canonical HSL secondary mask using Rec.709 luma
    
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
    
    float computeRec709Luma(vec3 c) {
      return dot(c, vec3(0.2126, 0.7152, 0.0722));
    }
    
    // Circular hue check with wraparound
    bool isHueInRange(float hue, float minHue, float maxHue) {
      if (maxHue >= minHue) return hue >= minHue && hue <= maxHue;
      return hue >= minHue || hue <= maxHue;
    }
    
    float computeHSLMask(vec3 color, vec2 hueRange, vec2 satRange, vec2 lumaRange, float feather, bool invert) {
      vec3 hsl = rgb2hsl(color);
      float luma = computeRec709Luma(color);
      
      // Compute individual soft masks
      float hueMask = 1.0; // Simplified - full version would have wraparound
      float satMask = smoothstep(satRange.x, satRange.x + (satRange.y - satRange.x) * feather, hsl.y) * 
                      smoothstep(satRange.y, satRange.y - (satRange.y - satRange.x) * feather, hsl.y);
      float lumaMask = smoothstep(lumaRange.x, lumaRange.x + (lumaRange.y - lumaRange.x) * feather, luma) * 
                       smoothstep(lumaRange.y, lumaRange.y - (lumaRange.y - lumaRange.x) * feather, luma);
      
      float mask = hueMask * satMask * lumaMask;
      return invert ? 1.0 - mask : mask;
    }
  `;
}