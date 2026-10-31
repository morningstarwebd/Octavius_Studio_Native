// ─── Mask canonicalization (snapshot boundary) ───────────────────────────────
//
// The editor's `Mask` model (engine-core.ts) is stored in CANVAS PIXEL units:
//   - oval:   centerX/centerY (px), radiusX/radiusY (px)
//   - rect:   x/y (top-left px), width/height (px), cornerRadius (px)
//   - custom: points[].{x,y} (px), optional bezier handles
//   - feather (px), opacity (0..100), expansion (px)
//
// The native runtime (native-export-runtime) consumes a FROZEN normalized
// schema (0..1 element-local, opacity 0..1, feather as fraction of width).
// This module is the single place that converts editor units → canonical
// schema, so the runtime contract stays clean and the preview (which is
// edited to match) and the runtime share identical geometry + semantics.
//
// Coordinate space: the editor `Mask` model is stored in CANVAS PIXEL units
// (the MaskOverlay draws over the canvas; `getCombinedMaskStyle` renders the
// SVG mask at canvas dims over the canvas-sized media container). Both native
// backends evaluate masks through NORMALIZED fractions (CPU maps sample →
// nx = sx/src_w, GPU evaluates in the mask leaf texture space), so the
// canonical basis is the canvas: elemW/elemH here MUST be the sequence canvas
// size (see createExportSnapshot) — never details.width (source dims), which
// would re-scale mask geometry and feather for every non-canvas-sized source.

import type { Mask, MaskPoint } from "../../engine/engine-core";
import { flattenMaskPoints, SEGMENTS_PER_CURVE, type Pt } from "../mask-geometry";

const SEGMENTS = SEGMENTS_PER_CURVE;

/**
 * Additive matte-source fields (Phase 2). Emitted only when the mask names a
 * matte set, so geometry entries stay byte-identical. The native evaluator
 * reads these exact wire names (`parse_matte_input`); defaults are spelled out
 * here because this module is the snapshot contract.
 */
function matteFields(mask: Mask): Record<string, unknown> {
  if (!mask.matteSetId) return {};
  // A matte sequence is only valid if it has an authoritative version or is an explicit matte mask.
  // Unstaged or transient matteSetId tags on vector geometry must evaluate through vector geometry,
  // preventing the native renderer from aborting on missing un-staged disk frames.
  if ((mask.type as string) !== "matte" && (typeof mask.matteVersion !== "number" || mask.matteVersion <= 0)) {
    return {};
  }
  return {
    matteSetId: mask.matteSetId,
    ...(typeof mask.matteVersion === "number" ? { matteVersion: mask.matteVersion } : {}),
    ...(mask.matteAssetId ? { matteAssetId: mask.matteAssetId } : {}),
    ...(typeof mask.mattePtsUs === "number"
      ? { mattePtsUs: Math.round(mask.mattePtsUs) }
      : {}),
    ...(typeof mask.matteWidth === "number" ? { matteWidth: mask.matteWidth } : {}),
    ...(typeof mask.matteHeight === "number" ? { matteHeight: mask.matteHeight } : {}),
    matteFormat: mask.matteFormat ?? "r8",
    matteAlpha: mask.matteAlpha ?? "coverage",
    missingMatte: mask.missingMatte ?? "fail",
    ...(mask.matteTimeDomain && mask.matteTimeDomain !== "clip"
      ? { matteTimeDomain: mask.matteTimeDomain }
      : {}),
  };
}

/** Canonize a single editor `Mask` → canonical schema object (or null if disabled/invalid). */
export function canonicalizeMask(
  mask: Mask,
  elemW: number,
  elemH: number,
): Record<string, unknown> | null {
  // Already-canonical entries (the runtime wire schema — e.g. cert scenarios,
  // golden fixtures, or re-canonicalized snapshots) pass through untouched.
  // The editor Mask model ALWAYS carries an explicit `enabled` flag
  // (engine-core.ts), while canonical wire entries omit it, so
  // `enabled === undefined` is an unambiguous discriminator. Canonical fields
  // are already in runtime units: x/y center-based 0..1, width/height 0..1,
  // feather = fraction of element width, opacity 0..1, points normalized.
  if (mask.enabled === undefined) {
    const t = (mask as unknown as { type?: unknown }).type;
    if (t === "oval" || t === "rectangle" || t === "custom" || t === "matte") {
      return { ...(mask as unknown as Record<string, unknown>) };
    }
    return null;
  }

  if (!mask.enabled) return null;

  const opacity = Math.max(0, Math.min(1, (mask.opacity ?? 100) / 100));
  const feather = elemW > 0 ? Math.max(0, mask.feather) / elemW : 0;

  if (mask.type === "oval") {
    const expansion = mask.expansion || 0;
    const rx = Math.max(0, mask.radiusX + expansion);
    const ry = Math.max(0, mask.radiusY + expansion);
    return {
      id: mask.id,
      enabled: true,
      type: "oval",
      x: elemW > 0 ? mask.centerX / elemW : 0.5,
      y: elemH > 0 ? mask.centerY / elemH : 0.5,
      width: elemW > 0 ? (2 * rx) / elemW : 0,
      height: elemH > 0 ? (2 * ry) / elemH : 0,
      rotation: 0,
      cornerRadius: 0,
      feather,
      opacity,
      inverted: !!mask.inverted,
      combine: mask.combine ?? "lighten",
      ...matteFields(mask),
      points: [],
    };
  }

  if (mask.type === "rectangle") {
    const expansion = mask.expansion || 0;
    let x = mask.x || 0;
    let y = mask.y || 0;
    let w = mask.width || 0;
    let h = mask.height || 0;
    const cx = x + w / 2;
    const cy = y + h / 2;
    x = cx - (w / 2 + expansion);
    y = cy - (h / 2 + expansion);
    w = w + expansion * 2;
    h = h + expansion * 2;
    // Editor cornerRadius is a single px value (rx == ry). The runtime treats
    // cornerRadius as a fraction r where the physical radius is r*half-width in
    // x and r*half-height in y, so r = 2*cornerRadius/width keeps px radius equal.
    const cornerRadius =
      w > 0 ? Math.max(0, Math.min(1, (2 * (mask.cornerRadius || 0)) / w)) : 0;
    return {
      id: mask.id,
      enabled: true,
      type: "rectangle",
      x: elemW > 0 ? (x + w / 2) / elemW : 0.5,
      y: elemH > 0 ? (y + h / 2) / elemH : 0.5,
      width: elemW > 0 ? w / elemW : 0,
      height: elemH > 0 ? h / elemH : 0,
      rotation: 0,
      cornerRadius,
      feather,
      opacity,
      inverted: !!mask.inverted,
      combine: mask.combine ?? "lighten",
      ...matteFields(mask),
      points: [],
    };
  }

  if (mask.type === "custom") {
    const pts: MaskPoint[] = mask.points || [];
    if (pts.length < 3) return null;
    const norm = (p: Pt): Pt => ({
      x: elemW > 0 ? p.x / elemW : 0,
      y: elemH > 0 ? p.y / elemH : 0,
    });
    // Flatten bezier handles to a dense polygon so the runtime polygon SDF
    // approximates the true Bézier path used by the preview. Open paths use
    // straight segments between consecutive points (no closing curve).
    // Normalize points AND handles first so the flattened curve is identical
    // to the historical normalize-then-flatten order (golden parity).
    const closed = mask.closed !== false;
    const normPts = pts.map((p) => ({
      x: norm(p).x,
      y: norm(p).y,
      handleIn: p.handleIn ? norm(p.handleIn) : undefined,
      handleOut: p.handleOut ? norm(p.handleOut) : undefined,
    }));
    const out: Pt[] = flattenMaskPoints(normPts, closed);

    const bezierPath = {
      closed,
      vertices: pts.map((p) => ({
        id: p.id,
        p: [elemW > 0 ? p.x / elemW : 0, elemH > 0 ? p.y / elemH : 0],
        handle_in: [
          p.handleIn && elemW > 0 ? p.handleIn.x / elemW : 0,
          p.handleIn && elemH > 0 ? p.handleIn.y / elemH : 0,
        ],
        handle_out: [
          p.handleOut && elemW > 0 ? p.handleOut.x / elemW : 0,
          p.handleOut && elemH > 0 ? p.handleOut.y / elemH : 0,
        ],
      })),
    };

    const pathKeyframes = (mask.pathKeyframes || []).map((kf) => ({
      id: kf.id,
      time: kf.time,
      interpolation: kf.interpolation || "linear",
      bezierPath: {
        closed: kf.closed !== false,
        vertices: (kf.points || []).map((p) => ({
          id: p.id,
          p: [elemW > 0 ? p.x / elemW : 0, elemH > 0 ? p.y / elemH : 0],
          handle_in: [
            p.handleIn && elemW > 0 ? p.handleIn.x / elemW : 0,
            p.handleIn && elemH > 0 ? p.handleIn.y / elemH : 0,
          ],
          handle_out: [
            p.handleOut && elemW > 0 ? p.handleOut.x / elemW : 0,
            p.handleOut && elemH > 0 ? p.handleOut.y / elemH : 0,
          ],
        })),
      },
    }));

    return {
      id: mask.id,
      enabled: true,
      type: "custom",
      x: 0.5,
      y: 0.5,
      width: 0,
      height: 0,
      rotation: 0,
      cornerRadius: 0,
      feather,
      // Pen/polygon expansion as a fraction of the element width — the
      // runtime SDF shifts by `d - expansion_norm * elem_w` px, matching the
      // preview's stroke dilation / miter erosion. Oval/rect pre-apply
      // expansion into their geometry (unchanged legacy behavior), so this
      // field is consumed for custom shapes only.
      expansion: elemW > 0 ? (mask.expansion || 0) / elemW : 0,
      opacity,
      inverted: !!mask.inverted,
      combine: mask.combine ?? "lighten",
      ...matteFields(mask),
      bezierPath,
      ...(pathKeyframes.length > 0 ? { pathKeyframes } : {}),
      points: out.map((p) => ({ x: p.x, y: p.y })),
    };
  }

  // A matte-backed mask carries no geometry — its coverage comes from the staged
  // set named by `matteSetId`. Dropping it here would make the native export
  // mask nothing while the preview still painted the matte, so this branch is a
  // parity requirement, not a convenience.
  if ((mask as unknown as { type?: unknown }).type === "matte") {
    if (!mask.matteSetId) return null;
    return {
      id: mask.id,
      enabled: true,
      type: "matte",
      x: 0.5,
      y: 0.5,
      width: 0,
      height: 0,
      rotation: 0,
      cornerRadius: 0,
      feather,
      // Matte refinement is raster: the native evaluator reads the same two
      // element-fraction controls the geometry masks use.
      expansion: elemW > 0 ? (mask.expansion || 0) / elemW : 0,
      opacity,
      inverted: !!mask.inverted,
      combine: mask.combine ?? "lighten",
      ...matteFields(mask),
      points: [],
    };
  }

  return null;
}

/** Canonize clip-level `details.masks` in place. */
export function canonicalizeClipMasks(
  details: Record<string, unknown>,
  elemW: number,
  elemH: number,
): Record<string, unknown> {
  const masks = details.masks as { masks?: Mask[] } | undefined;
  if (!masks || !Array.isArray(masks.masks)) return details;
  const out = masks.masks
    .map((m) => canonicalizeMask(m, elemW, elemH))
    .filter((m): m is Record<string, unknown> => m !== null);
  details.masks = { masks: out };
  return details;
}

/**
 * Canonize effect-level masks in `params` in place.
 * - `effectMasks` (canonical editor model) → canonical schema.
 * - `cdlMasks` (legacy ASC CDL dual system) → migrated into `effectMasks`, then
 *   removed, so the runtime consumes exactly ONE mask representation.
 */
export function canonicalizeEffectMasks(
  params: Record<string, unknown>,
  elemW: number,
  elemH: number,
): Record<string, unknown> {
  const em = params.effectMasks as { masks?: Mask[] } | undefined;
  if (em && Array.isArray(em.masks)) {
    const out = em.masks
      .map((m) => canonicalizeMask(m, elemW, elemH))
      .filter((m): m is Record<string, unknown> => m !== null);
    params.effectMasks = { masks: out };
  }

  const cdl = params.cdlMasks as { masks?: Mask[] } | undefined;
  if (cdl && Array.isArray(cdl.masks) && !params.effectMasks) {
    const out = cdl.masks
      .map((m) => canonicalizeMask(m, elemW, elemH))
      .filter((m): m is Record<string, unknown> => m !== null);
    params.effectMasks = { masks: out };
  }
  if ("cdlMasks" in params) delete params.cdlMasks;

  return params;
}
