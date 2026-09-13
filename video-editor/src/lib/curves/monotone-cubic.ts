/**
 * monotone-cubic.ts
 * ─────────────────────────────────────────────────────────────
 * Monotone Cubic Hermite (PCHIP) Interpolation
 * 
 * Implementation follows Fritsch-Carlson method to ensure:
 * - Shape-preserving (no overshoot/undershoot)
 * - C¹ continuity (smooth first derivative)
 * - Monotonic segments (no oscillation)
 * 
 * Reference: Fritsch, F.N. & Carlson, D.A. (1980)
 * "Monotone Piecewise Cubic Interpolation"
 * SIAM Journal on Numerical Analysis
 */

export interface Point {
  x: number;  // 0-1 normalized
  y: number;  // 0-1 normalized
}

export interface CurveConfig {
  isCircular?: boolean;   // For hue curves (wrap-around)
  lutSize?: number;      // Default 512
  clampOutput?: boolean; // Clamp result to [0,1]
}

/**
 * Compute secant slope between adjacent points
 */
function computeSecantSlopes(points: Point[]): number[] {
  const n = points.length;
  if (n < 2) return [];
  
  const slopes: number[] = [];
  
  for (let i = 0; i < n - 1; i++) {
    const dx = points[i + 1].x - points[i].x;
    const dy = points[i + 1].y - points[i].y;
    
    if (dx === 0) {
      slopes.push(0);
    } else {
      slopes.push(dy / dx);
    }
  }
  
  return slopes;
}

/**
 * PCHIP slope computation - Fritsch-Carlson method
 * 
 * Ensures monotonicity by adjusting slopes when:
 * - Adjacent secant signs differ (local extremum)
 * - Segment would overshoot
 */
function computePchipSlopes(points: Point[]): number[] {
  const n = points.length;
  if (n < 2) return new Array(n).fill(0);
  
  const secants = computeSecantSlopes(points);
  const slopes: number[] = new Array(n).fill(0);
  
  // Handle endpoints
  if (n === 2) {
    slopes[0] = secants[0];
    slopes[1] = secants[0];
    return slopes;
  }
  
  // Interior points - Fritsch-Carlson
  for (let i = 0; i < n; i++) {
    if (i === 0) {
      // Left endpoint: use forward difference
      slopes[i] = secants[0];
    } else if (i === n - 1) {
      // Right endpoint: use backward difference
      slopes[i] = secants[n - 2];
    } else {
      // Interior: harmonic mean of adjacent secants
      const s0 = secants[i - 1];
      const s1 = secants[i];
      
      // Check for local extremum (sign change)
      if (s0 * s1 <= 0) {
        slopes[i] = 0;
      } else {
        // Harmonic mean (shape-preserving)
        const hMean = 3 * (s0 * s1) / (s0 + s1);
        
        // Additional monotonicity constraint (Betrtstein et al.)
        // Prevent overshoot: limit slope magnitude
        const dx0 = points[i].x - points[i - 1].x;
        const dx1 = points[i + 1].x - points[i].x;
        
        const alpha = (s0 * dx1) / (dx0 + dx1);
        const beta = (s1 * dx0) / (dx0 + dx1);
        
        const maxSlope = Math.max(
          Math.abs(s0) * dx0 / (dx0 + dx1),
          Math.abs(s1) * dx1 / (dx0 + dx1)
        ) * 3;
        
        slopes[i] = Math.max(-maxSlope, Math.min(maxSlope, hMean));
      }
    }
  }
  
  return slopes;
}

/**
 * Evaluate Hermite basis functions at t ∈ [0,1]
 */
function hermiteBasis(t: number): {
  h00: number; h10: number;
  h01: number; h11: number;
} {
  const t2 = t * t;
  const t3 = t2 * t;
  
  // Standard cubic Hermite basis
  const h00 = 2 * t3 - 3 * t2 + 1;
  const h10 = t3 - 2 * t2 + t;
  const h01 = -2 * t3 + 3 * t2;
  const h11 = t3 - t2;
  
  return { h00, h10, h01, h11 };
}

/**
 * Evaluate PCHIP interpolation at x
 * 
 * @param x - Input value in [0,1]
 * @returns Interpolated value in [0,1] (unless clampOutput=false)
 */
export function evaluatePchip(
  points: Point[],
  x: number,
  config: CurveConfig = {}
): number {
  const {
    isCircular = false,
    lutSize = 512,
    clampOutput = true
  } = config;
  
  // Handle edge cases
  if (points.length === 0) {
    return 1; // Identity: no modification
  }
  
  if (points.length === 1) {
    return points[0].y;
  }
  
  // Clamp input to valid range (for non-circular)
  if (!isCircular) {
    x = Math.max(0, Math.min(1, x));
  }
  
  // Find enclosing segment via binary search
  let lo = 0;
  let hi = points.length - 1;
  
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (points[mid].x <= x) {
      lo = mid;
    } else {
      hi = mid - 1;
    }
  }
  
  // Handle boundary cases
  if (lo === 0) {
    return points[0].y;
  }
  if (lo >= points.length - 1) {
    return points[points.length - 1].y;
  }
  
  // Get segment endpoints
  const p0 = points[lo];
  const p1 = points[lo + 1];
  const dx = p1.x - p0.x;
  
  // Avoid division by zero
  if (dx === 0) {
    return p0.y;
  }
  
  // Normalize x to segment local coordinates
  const t = (x - p0.x) / dx;
  
  // Compute local slopes using PCHIP
  const slopes = computePchipSlopes(points);
  const m0 = slopes[lo];
  const m1 = slopes[lo + 1];
  
  // Evaluate cubic Hermite
  const { h00, h10, h01, h11 } = hermiteBasis(t);
  let y = h00 * p0.y + h10 * m0 * dx + h01 * p1.y + h11 * m1 * dx;
  
  // Handle circular (hue) wrapping
  if (isCircular) {
    // Normalize to [0,1]
    y = ((y % 1) + 1) % 1;
  }
  
  // Clamp output if configured
  if (clampOutput) {
    y = Math.max(0, Math.min(1, y));
  }
  
  return y;
}

/**
 * Generate PCHIP-based lookup table
 * 
 * @param points - Control points (unsorted, will be sorted internally)
 * @param lutSize - Number of samples (default 512)
 * @returns Float32Array of lutSize values in [0,1]
 */
export function generateLUT(
  points: Point[],
  lutSize: number = 512
): Float32Array {
  // Sort points by x
  const sorted = [...points].sort((a, b) => a.x - b.x);
  
  // Inject implicit endpoints if not present
  const hasZero = sorted.some(p => Math.abs(p.x) < 0.001);
  const hasOne = sorted.some(p => Math.abs(p.x - 1) < 0.001);
  
  if (!hasZero) {
    sorted.unshift({ x: 0, y: 1 }); // Identity at origin
  }
  if (!hasOne) {
    sorted.push({ x: 1, y: 1 }); // Identity at end
  }
  
  // Re-sort after injection
  sorted.sort((a, b) => a.x - b.x);
  
  // Generate LUT
  const lut = new Float32Array(lutSize);
  
  for (let i = 0; i < lutSize; i++) {
    const x = i / (lutSize - 1);
    lut[i] = evaluatePchip(sorted, x, { lutSize });
  }
  
  return lut;
}

/**
 * Apply curve to a single value (CPU fallback)
 * 
 * @param points - Control points
 * @param value - Input value in [0,1]
 * @returns Transformed value in [0,1]
 */
export function applyCurve(
  points: Point[],
  value: number
): number {
  return evaluatePchip(points, value);
}

/**
 * Validate control points
 * - Ensure sorted order
 * - Remove duplicates
 * - Clamp to [0,1]
 */
export function validatePoints(points: Point[]): Point[] {
  const validated: Point[] = [];
  
  for (const p of points) {
    // Skip if too close to existing point
    const tooClose = validated.some(
      existing => Math.abs(existing.x - p.x) < 0.002
    );
    if (tooClose) continue;
    
    validated.push({
      x: Math.max(0, Math.min(1, p.x)),
      y: Math.max(0, Math.min(1, p.y))
    });
  }
  
  // Ensure sorted
  validated.sort((a, b) => a.x - b.x);
  
  return validated;
}

/**
 * Create three-point picker kernel
 * 
 * @param centerY - Center luma value (0-1)
 * @param width - Half-width of kernel (default 0.125)
 * @param centerValue - Value at center point (default 128/255 ≈ 0.5)
 */
export function createThreePointKernel(
  centerY: number,
  width: number = 0.125,
  centerValue: number = 0.5
): Point[] {
  // Clamp center to valid range
  const center = Math.max(0.125, Math.min(0.875, centerY));
  
  // Calculate left/right boundaries
  const leftY = Math.max(0, center - width);
  const rightY = Math.min(1, center + width);
  
  return [
    { x: leftY, y: 1 },        // Identity at left (no change)
    { x: center, y: centerValue }, // Center (user adjustment)
    { x: rightY, y: 1 }        // Identity at right (no change)
  ];
}

/**
 * Insert kernel into existing curve
 * Merges with existing points, maintaining constraints
 */
export function insertKernel(
  existingPoints: Point[],
  kernel: Point[]
): Point[] {
  const merged = [...existingPoints];
  
  // Remove points that would overlap with kernel center
  const kernelCenter = kernel[1].x;
  const filtered = merged.filter(
    p => Math.abs(p.x - kernelCenter) > 0.02
  );
  
  // Merge and re-validate
  return validatePoints([...filtered, ...kernel]);
}

/**
 * For hue (circular) curves - duplicate endpoints for wrapping
 */
export function prepareCircularCurve(points: Point[]): Point[] {
  const sorted = validatePoints(points);
  
  // Check if endpoints need duplication
  const hasZero = sorted.some(p => Math.abs(p.x) < 0.001);
  const hasOne = sorted.some(p => Math.abs(p.x - 1) < 0.001);
  
  if (!hasZero) {
    sorted.unshift({ x: 0, y: sorted[sorted.length - 1]?.y ?? 1 });
  }
  if (!hasOne) {
    sorted.push({ x: 1, y: sorted[0]?.y ?? 1 });
  }
  
  return sorted;
}