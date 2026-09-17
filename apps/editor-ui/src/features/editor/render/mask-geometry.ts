// ─── Shared mask geometry helpers (preview + canonicalization) ───────────────
//
// The pen/custom mask is stored as editor points with optional Bézier handles
// (engine-core `MaskPoint`). Both the preview SVG mask (video.tsx) and the
// export canonicalization (mask-canonicalize.ts) need the SAME flattened
// polygon and the SAME expansion semantics, so the math lives here once.
//
// Expansion contract (defined by the native runtime's SDF, `d - expansionPx`):
//   - dilation (e > 0): exact round (disc) dilation of the filled shape.
//   - erosion  (e < 0): exact intersection of inward-shifted half-planes
//     (miter offset) — exact for convex polygons, approximate for concave
//     near the collapse radius, where the native SDF collapses to empty
//     coverage and the polygon offset self-intersects.
//
// Preview renders dilation via the SVG stroke trick:
//   fill ∪ stroke(fill, width = 2e, round joins)
//     = { p : dist(p, shape) <= e }   (exact disc dilation)
// and erosion via the miter vertex offset below.

export type Pt = { x: number; y: number };

export const SEGMENTS_PER_CURVE = 32;

/** Flatten one cubic Bézier into line segments (centralized — do NOT re-implement elsewhere). */
export function flattenCubic(
  p0: Pt,
  p1: Pt,
  p2: Pt,
  p3: Pt,
  segments: number,
): Pt[] {
  const out: Pt[] = [];
  for (let i = 1; i <= segments; i++) {
    const t = i / segments;
    const u = 1 - t;
    const a = u * u * u;
    const b = 3 * u * u * t;
    const c = 3 * u * t * t;
    const d = t * t * t;
    out.push({
      x: a * p0.x + b * p1.x + c * p2.x + d * p3.x,
      y: a * p0.y + b * p1.y + c * p2.y + d * p3.y,
    });
  }
  return out;
}

export type MaskPointLike = Pt & {
  handleIn?: Pt;
  handleOut?: Pt;
};

/**
 * Flatten editor mask points (with optional Bézier handles) into a dense
 * polygon. When `closed` is false, curve segments are NOT flattened — the
 * points join with straight segments (matching the historical canonicalize
 * behavior for open paths).
 */
export function flattenMaskPoints(pts: MaskPointLike[], closed = true): Pt[] {
  const out: Pt[] = [];
  for (let i = 0; i < pts.length; i++) {
    const curr = pts[i];
    const next = pts[(i + 1) % pts.length];
    const hasCurve = !!(curr.handleOut || next.handleIn);
    if (hasCurve && closed) {
      const seg = flattenCubic(
        curr,
        curr.handleOut || curr,
        next.handleIn || next,
        next,
        SEGMENTS_PER_CURVE,
      );
      for (const s of seg) out.push(s);
    } else {
      out.push({ x: curr.x, y: curr.y });
    }
  }
  return out;
}

/** Signed area (positive = CCW) of a polygon given as a point loop. */
export function polygonSignedArea(pts: Pt[]): number {
  let a = 0;
  for (let i = 0; i < pts.length; i++) {
    const p = pts[i];
    const q = pts[(i + 1) % pts.length];
    a += p.x * q.y - q.x * p.y;
  }
  return a / 2;
}

/**
 * Erode a polygon inward by `dist` px (dist > 0 erodes). Exact for convex
 * polygons (half-plane intersection = miter vertex offset); self-intersects
 * for concave shapes near the collapse radius. Returns null when the offset
 * collapses (native SDF would give empty coverage there).
 */
export function erodePolygon(pts: Pt[], dist: number): Pt[] | null {
  const n = pts.length;
  if (n < 3 || dist <= 0) return pts;
  const area = polygonSignedArea(pts);
  if (Math.abs(area) < dist * dist) return null; // smaller than the erosion — collapses
  // Inward normal orientation: CCW (positive area) keeps interior on the left
  // of each directed edge, so the inward normal is the left normal.
  const ccw = area > 0;

  // Shift each edge line inward by `dist`; new vertices are the intersections
  // of consecutive shifted lines (miter offset).
  const lines: { p: Pt; n: Pt }[] = [];
  for (let i = 0; i < n; i++) {
    const a = pts[i];
    const b = pts[(i + 1) % n];
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const len = Math.hypot(dx, dy);
    if (len < 1e-9) return null;
    const ux = dx / len;
    const uy = dy / len;
    // Left normal of the edge direction; flip for CW winding.
    const nx = ccw ? -uy : uy;
    const ny = ccw ? ux : -ux;
    // Line: { p + t*u }, offset so that the interior side gains `dist`:
    // every point q on the shifted line satisfies dot(q - a, n) = dist.
    lines.push({ p: { x: a.x, y: a.y }, n: { x: nx, y: ny } });
  }

  const out: Pt[] = [];
  for (let i = 0; i < n; i++) {
    const cur = lines[i];
    const prev = lines[(i - 1 + n) % n];
    const q = intersectOffsetLines(prev, cur, dist);
    out.push(q);
  }

  // Collapse guard: the eroded polygon must keep its orientation and area.
  const newArea = polygonSignedArea(out);
  if (ccw ? newArea <= 1e-6 : newArea >= -1e-6) return null;
  return out;
}

/** Intersect two inward-offset edge lines (miter vertex). */
function intersectOffsetLines(l1: { p: Pt; n: Pt }, l2: { p: Pt; n: Pt }, dist: number): Pt {
  // Shifted line i passes through p_i + n_i * dist with direction u_i = perp(n_i).
  const ax = l1.p.x + l1.n.x * dist;
  const ay = l1.p.y + l1.n.y * dist;
  const bx = l2.p.x + l2.n.x * dist;
  const by = l2.p.y + l2.n.y * dist;
  const ux = -l1.n.y;
  const uy = l1.n.x;
  const vx = -l2.n.y;
  const vy = l2.n.x;
  const denom = ux * vy - uy * vx;
  if (Math.abs(denom) < 1e-9) {
    // Parallel edges — no miter vertex; offset the shared original vertex by
    // the average normal instead (bevel).
    return { x: (ax + bx) / 2, y: (ay + by) / 2 };
  }
  const t = ((bx - ax) * vy - (by - ay) * vx) / denom;
  return { x: ax + ux * t, y: ay + uy * t };
}
