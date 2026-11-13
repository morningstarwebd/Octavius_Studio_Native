/**
 * curve-math.ts — Shared curve utilities (no UI)
 *
 * - Bezier string round-trip (copy/paste)
 * - Velocity / acceleration sampling (analysis views only — never editors)
 * - Thumbnail path precompute helpers
 */

// ─── Bezier string helpers ──────────────────────────────────────────────────

export interface BezierParams {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

const BEZIER_RE =
  /cubic-bezier\s*\(\s*([+-]?\d*\.?\d+)\s*,\s*([+-]?\d*\.?\d+)\s*,\s*([+-]?\d*\.?\d+)\s*,\s*([+-]?\d*\.?\d+)\s*\)/i;

export function formatBezier(b: BezierParams): string {
  return `cubic-bezier(${b.x1.toFixed(3)}, ${b.y1.toFixed(3)}, ${b.x2.toFixed(3)}, ${b.y2.toFixed(3)})`;
}

/** Parse a cubic-bezier(...) string. Returns null on invalid input. */
export function parseBezier(s: string): BezierParams | null {
  const m = s.match(BEZIER_RE);
  if (!m) return null;
  const x1 = Number(m[1]);
  const y1 = Number(m[2]);
  const x2 = Number(m[3]);
  const y2 = Number(m[4]);
  if (![x1, y1, x2, y2].every(Number.isFinite)) return null;
  if (x1 < 0 || x1 > 1 || x2 < 0 || x2 > 1) return null;
  return { x1, y1, x2, y2 };
}

// ─── Velocity / acceleration — derived analysis views only ──────────────────
// Central differences of the segment progress function. These are DISPLAY
// values, not editor inputs and not evaluation paths. h = 1e-4 for the first
// difference (error ~1e-8) and h = 1e-3 for the second (display smoothing).

/** Central-difference velocity at local time u for a sampler `f(u) -> progress`. */
export function velocityAt(f: (u: number) => number, u: number, h = 1e-4): number {
  const a = f(Math.max(0, u - h));
  const b = f(Math.min(1, u + h));
  if (!Number.isFinite(a) || !Number.isFinite(b)) return 0;
  return (b - a) / (2 * h);
}

/** Second derivative at u (acceleration). Uses a wider stencil for stability. */
export function accelerationAt(f: (u: number) => number, u: number, h = 1e-3): number {
  const a = f(Math.max(0, u - h));
  const b = f(Math.min(1, u + h));
  const c = f(u);
  if (!Number.isFinite(a) || !Number.isFinite(b) || !Number.isFinite(c)) return 0;
  return (b - 2 * c + a) / (h * h);
}

// ─── Thumbnail path helpers ─────────────────────────────────────────────────

export interface SamplePoint {
  x: number; // 0..1
  y: number; // progress (may exceed 0..1 for physics)
}

/**
 * Sample a single-segment progress function into n points for SVG path rendering.
 * Clamped to a viewport if `clampY` is set — otherwise y is raw progress.
 */
export function sampleProgress(
  f: (u: number) => number,
  n: number,
  clampY?: { min: number; max: number },
): SamplePoint[] {
  const out: SamplePoint[] = [];
  for (let i = 0; i <= n; i++) {
    const u = i / n;
    let y = f(u);
    if (!Number.isFinite(y)) y = u;
    if (clampY) y = Math.max(clampY.min, Math.min(clampY.max, y));
    out.push({ x: u, y });
  }
  return out;
}

/** Build an SVG `d` path for a thumbnail (viewport 0..1 in both axes). */
export function thumbnailPath(
  f: (u: number) => number,
  width: number,
  height: number,
  samples: number = 40,
): string {
  const pts = sampleProgress(f, samples);
  if (pts.length === 0) return "";
  // Map (x,y) in [0,1] → SVG coords. y=1 at top, y=0 at bottom.
  const toSvg = (p: SamplePoint) =>
    `${(p.x * width).toFixed(2)},${((1 - p.y) * height).toFixed(2)}`;
  let d = `M ${toSvg(pts[0])}`;
  for (let i = 1; i < pts.length; i++) d += ` L ${toSvg(pts[i])}`;
  return d;
}
