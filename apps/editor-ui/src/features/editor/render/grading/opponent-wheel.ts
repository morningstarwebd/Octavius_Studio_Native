/**
 * opponent-wheel.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical opponent-color wheel math.
 * Converts between UI wheel position and chroma bias vectors.
 * 
 * This is the single source of truth for wheel transformations.
 * All implementations (UI, preview, engine, fallback) MUST use this.
 */

export interface WheelPosition {
  x: number;  // -1 to 1 (right = positive)
  y: number;  // -1 to 1 (up = positive in UI coords, but -Y in chroma)
}

export interface RGBBias {
  r: number;  // -100 to 100
  g: number;  // -100 to 100
  b: number;  // -100 to 100
}

/**
 * Convert wheel position to RGB chroma bias.
 * This is the canonical forward transform.
 * 
 * @param position - Wheel position {x, y} in -1 to 1 range
 * @returns RGB bias {r, g, b} in -100 to 100 range
 */
export function wheelPositionToBias(position: WheelPosition): RGBBias {
  const { x, y } = position;
  const dist = Math.sqrt(x * x + y * y);
  
  // Dead zone at center
  if (dist < 0.05) {
    return { r: 0, g: 0, b: 0 };
  }
  
  let nx = x;
  let ny = y;
  
  // Clamp to circle boundary
  if (dist > 1) {
    nx /= dist;
    ny /= dist;
  }
  
  // Vector to chroma (opponent color axes)
  // Right = Red, Up = Magenta, Left = Cyan, Down = Green
  let bias = [
    nx,        // red axis (right)
    -ny,       // green axis (down in UI = negative)
    ny         // blue axis (up in UI = positive)
  ];
  
  // CRITICAL: Luma-neutral projection (energy-conserving)
  // Project out luma component to preserve neutrality
  const luma = 0.2126 * bias[0] + 0.7152 * bias[1] + 0.0722 * bias[2];
  bias[0] -= luma;
  bias[1] -= luma;
  bias[2] -= luma;
  
  // Non-linear sensitivity - better control near center
  const strength = Math.pow(dist, 1.8) * 50;
  bias = bias.map(v => v * strength);
  
  // Clamp to valid range
  return {
    r: Math.max(-100, Math.min(100, Math.round(bias[0]))),
    g: Math.max(-100, Math.min(100, Math.round(bias[1]))),
    b: Math.max(-100, Math.min(100, Math.round(bias[2])))
  };
}

/**
 * Convert RGB chroma bias to approximate wheel position.
 * This is the inverse transform (approximation since forward is non-linear).
 * 
 * @param bias - RGB bias {r, g, b} in -100 to 100 range
 * @returns Approximate wheel position {x, y}
 */
export function biasToWheelPosition(bias: RGBBias): WheelPosition {
  // Use R and B as primary axes for approximation
  // This is not perfectly invertible due to luma-neutral projection
  const x = bias.r / 100;
  const y = -bias.b / 100;  // Inverted: B positive -> Y negative
  
  return {
    x: Math.max(-1, Math.min(1, x)),
    y: Math.max(-1, Math.min(1, y))
  };
}

/**
 * Convert wheel position to GLSL vec3 for shader uniforms.
 * 
 * @param position - Wheel position {x, y}
 * @returns vec3 for GLSL uniform
 */
export function positionToGLSLUniform(position: WheelPosition): [number, number, number] {
  const bias = wheelPositionToBias(position);
  return [
    bias.r / 100,  // Normalize to -1 to 1
    bias.g / 100,
    bias.b / 100
  ];
}

/**
 * Compute opponent-space vector from RGB.
 * Useful for shader color space conversions.
 * 
 * @param rgb - RGB color {r, g, b} normalized 0-1
 * @returns Opponent space vector {R-G, G-B, B-R}
 */
export function rgbToOpponentSpace(rgb: { r: number; g: number; b: number }): { rg: number; gb: number; br: number } {
  return {
    rg: rgb.r - rgb.g,
    gb: rgb.g - rgb.b,
    br: rgb.b - rgb.r
  };
}

/**
 * Convert opponent-space vector back to RGB (normalized).
 * 
 * @param opponent - Opponent space vector {rg, gb, br}
 * @returns RGB {r, g, b} normalized 0-1 (approximately)
 */
export function opponentSpaceToRGB(opponent: { rg: number; gb: number; br: number }): { r: number; g: number; b: number } {
  // Solving the linear system:
  // rg = r - g
  // gb = g - b
  // br = b - r
  // 
  // Using the identity: rg + gb + br = 0
  // We can derive: r = (rg - br) / 3, g = (gb - rg) / 3, b = (br - gb) / 3
  
  const r = (opponent.rg - opponent.br) / 3;
  const g = (opponent.gb - opponent.rg) / 3;
  const b = (opponent.br - opponent.gb) / 3;
  
  // Add back luma (assuming neutral gray)
  const luma = 0.2126 * 0.5 + 0.7152 * 0.5 + 0.0722 * 0.5;
  
  return {
    r: Math.max(0, Math.min(1, r + luma)),
    g: Math.max(0, Math.min(1, g + luma)),
    b: Math.max(0, Math.min(1, b + luma))
  };
}

/**
 * Generate GLSL snippet for opponent wheel conversion.
 * Use this in shaders for consistent math.
 */
export function getOpponentWheelGLSL(): string {
  return `
    // Canonical opponent wheel conversion
    vec3 wheelPositionToBias(vec2 pos) {
      float dist = length(pos);
      if (dist < 0.05) return vec3(0.0);
      
      vec2 npos = dist > 1.0 ? pos / dist : pos;
      
      // Opponent axes: R, G, B
      vec3 bias = vec3(npos.x, -npos.y, npos.y);
      
      // Luma-neutral projection (Rec.709)
      float luma = dot(bias, vec3(0.2126, 0.7152, 0.0722));
      bias -= vec3(luma);
      
      // Non-linear sensitivity
      float strength = pow(dist, 1.8) * 0.5;
      bias *= strength;
      
      return clamp(bias, -1.0, 1.0);
    }
  `;
}