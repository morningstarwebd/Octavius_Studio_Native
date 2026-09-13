/**
 * color-utils.ts
 * ─────────────────────────────────────────────────────────────
 * Common color transformation utilities.
 * RGB↔HSL, luminance calculations, color space helpers.
 * 
 * Used across all grading modules.
 */

/**
 * RGB to HSL (standard algorithm)
 */
export function rgbToHSL(r: number, g: number, b: number): { h: number; s: number; l: number } {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  
  if (max === min) {
    return { h: 0, s: 0, l: l * 100 };
  }
  
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  
  let h: number;
  if (max === r) {
    h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
  } else if (max === g) {
    h = ((b - r) / d + 2) * 60;
  } else {
    h = ((r - g) / d + 4) * 60;
  }
  
  return { h, s: s * 100, l: l * 100 };
}

/**
 * HSL to RGB (standard algorithm)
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
    r: hue2rgb(p, q, h + 1/3),
    g: hue2rgb(p, q, h),
    b: hue2rgb(p, q, h - 1/3)
  };
}

function hue2rgb(p: number, q: number, t: number): number {
  if (t < 0) t += 1;
  if (t > 1) t -= 1;
  if (t < 1/6) return p + (q - p) * 6 * t;
  if (t < 1/2) return q;
  if (t < 2/3) return p + (q - p) * (2/3 - t) * 6;
  return p;
}

/**
 * Compute Rec.709 luma (standard for video grading)
 */
export function computeLuma(r: number, g: number, b: number): number {
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/**
 * Compute luma using ITU-R BT.601 (older, more common for SD video)
 */
export function computeLumaBT601(r: number, g: number, b: number): number {
  return 0.299 * r + 0.587 * g + 0.114 * b;
}

/**
 * Compute luma using ITU-R BT.2100 (for HDR/Rec.2020)
 */
export function computeLumaBT2100(r: number, g: number, b: number): number {
  return 0.2627 * r + 0.6780 * g + 0.0593 * b;
}

/**
 * Clamp RGB to valid range
 */
export function clampRGB(r: number, g: number, b: number): { r: number; g: number; b: number } {
  return {
    r: Math.max(0, Math.min(1, r)),
    g: Math.max(0, Math.min(1, g)),
    b: Math.max(0, Math.min(1, b))
  };
}

/**
 * Linear interpolation between colors
 */
export function lerpColor(a: { r: number; g: number; b: number }, b: { r: number; g: number; b: number }, t: number): { r: number; g: number; b: number } {
  return {
    r: a.r + (b.r - a.r) * t,
    g: a.g + (b.g - a.g) * t,
    b: a.b + (b.b - a.b) * t
  };
}

/**
 * Mix colors using chromaticity-preserving blend
 * (better than simple lerp for color work)
 */
export function chromaPreservingMix(
  color1: { r: number; g: number; b: number },
  color2: { r: number; g: number; b: number },
  weight: number
): { r: number; g: number; b: number } {
  const luma1 = computeLuma(color1.r, color1.g, color1.b);
  const luma2 = computeLuma(color2.r, color2.g, color2.b);
  
  // Decompose to luma + chroma
  const chroma1 = { r: color1.r - luma1, g: color1.g - luma1, b: color1.b - luma1 };
  const chroma2 = { r: color2.r - luma2, g: color2.g - luma2, b: color2.b - luma2 };
  
  // Mix luma and chroma separately
  const mixedLuma = luma1 + (luma2 - luma1) * weight;
  const mixedChroma = {
    r: chroma1.r + (chroma2.r - chroma1.r) * weight,
    g: chroma1.g + (chroma2.g - chroma1.g) * weight,
    b: chroma1.b + (chroma2.b - chroma1.b) * weight
  };
  
  // Recombine
  return clampRGB(
    mixedLuma + mixedChroma.r,
    mixedLuma + mixedChroma.g,
    mixedLuma + mixedChroma.b
  );
}

/**
 * Gamma decode (apply gamma curve, e.g., sRGB to linear)
 */
export function gammaDecode(color: { r: number; g: number; b: number }, gamma: number = 2.2): { r: number; g: number; b: number } {
  return {
    r: Math.pow(Math.max(0, color.r), gamma),
    g: Math.pow(Math.max(0, color.g), gamma),
    b: Math.pow(Math.max(0, color.b), gamma)
  };
}

/**
 * Gamma encode (apply inverse gamma, e.g., linear to sRGB)
 */
export function gammaEncode(color: { r: number; g: number; b: number }, gamma: number = 2.2): { r: number; g: number; b: number } {
  return {
    r: Math.pow(Math.max(0, color.r), 1 / gamma),
    g: Math.pow(Math.max(0, color.g), 1 / gamma),
    b: Math.pow(Math.max(0, color.b), 1 / gamma)
  };
}

/**
 * sRGB to linear (IEC 61966-2-1)
 */
export function sRGBToLinear(color: { r: number; g: number; b: number }): { r: number; g: number; b: number } {
  return {
    r: color.r <= 0.04045 ? color.r / 12.92 : Math.pow((color.r + 0.055) / 1.055, 2.4),
    g: color.g <= 0.04045 ? color.g / 12.92 : Math.pow((color.g + 0.055) / 1.055, 2.4),
    b: color.b <= 0.04045 ? color.b / 12.92 : Math.pow((color.b + 0.055) / 1.055, 2.4)
  };
}

/**
 * Linear to sRGB (IEC 61966-2-1)
 */
export function linearToSRGB(color: { r: number; g: number; b: number }): { r: number; g: number; b: number } {
  return {
    r: color.r <= 0.0031308 ? color.r * 12.92 : 1.055 * Math.pow(color.r, 1/2.4) - 0.055,
    g: color.g <= 0.0031308 ? color.g * 12.92 : 1.055 * Math.pow(color.g, 1/2.4) - 0.055,
    b: color.b <= 0.0031308 ? color.b * 12.92 : 1.055 * Math.pow(color.b, 1/2.4) - 0.055
  };
}

/**
 * Check if two colors are approximately equal (within tolerance)
 */
export function colorsApproximatelyEqual(
  a: { r: number; g: number; b: number },
  b: { r: number; g: number; b: number },
  epsilon: number = 0.001
): boolean {
  return (
    Math.abs(a.r - b.r) < epsilon &&
    Math.abs(a.g - b.g) < epsilon &&
    Math.abs(a.b - b.b) < epsilon
  );
}