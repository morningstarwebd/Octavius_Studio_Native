/**
 * Canonical mask-stack → SVG builder shared by every browser surface
 * (video, image, and per-effect mask layers).
 *
 * The output for a geometry-only stack is byte-identical to the historical
 * `getCombinedMaskStyle` in `items/video.tsx`: the SVG luminance layer, blend
 * mode map, feather contract and seed rules are unchanged, so existing
 * projects render exactly as before.
 *
 * Matte entries are additive: their per-pixel luminance image replaces the
 * vector shape and the same rect/blend/seed machinery applies. The luminance
 * image is produced by `matte-luminance.ts`, which already folded in the
 * native mask semantics (invert, opacity, subtract complement) — feather and
 * tracking affine never apply to a matte entry, matching the Rust evaluator.
 */

import type { Mask, MaskCombineMode } from "../../engine/engine-core";
import { erodePolygon, flattenMaskPoints } from "../../render/mask-geometry";

export interface MaskStyleCss {
  maskImage?: string;
  maskSize?: string;
  maskPosition?: string;
  maskRepeat?: string;
  clipPath?: string;
}

export interface MaskLayerRender {
  /** Index within the enabled stack (matches the SVG filter id). */
  index: number;
  mode: MaskCombineMode;
  /** Full layer body: the frame rect plus this mask's shape or matte image. */
  body: string;
  filterDef: string;
  hasMatte: boolean;
}

export interface MaskStackRender {
  layers: MaskLayerRender[];
  seedWhite: boolean;
  hasMatte: boolean;
  maskId: string;
}

/** A matte mask resolves its coverage from a per-frame alpha source. */
export function isMatteMask(mask: Mask): boolean {
  return Boolean(mask.matteSetId);
}

export function isMaskEnabled(mask: Mask): boolean {
  return mask.enabled && (mask.type !== "custom" || !!(mask.points && mask.points.length >= 3));
}

const BLEND_BY_MODE: Record<MaskCombineMode, string> = {
  none: "normal",
  add: "screen",
  subtract: "multiply",
  intersect: "multiply",
  lighten: "lighten",
  darken: "darken",
  difference: "exclusion",
};

/** Luminance a matte layer paints when no frame is available (coverage 0). */
function placeholderLuminance(mask: Mask, subtract: boolean): number {
  const maskOpacity = (mask.opacity ?? 100) / 100;
  const vis = mask.inverted ? 1 : 1 - maskOpacity;
  return subtract ? 1 - vis : vis;
}

function constantFill(luminance: number): string {
  const g = Math.round(luminance * 255);
  return g >= 255 ? "white" : `rgb(${g},${g},${g})`;
}

function geometryShape(mask: Mask): string {
  if (mask.type === "oval") {
    const expansion = mask.expansion || 0;
    const rx = Math.max(0, mask.radiusX + expansion);
    const ry = Math.max(0, mask.radiusY + expansion);
    return `<ellipse cx="${mask.centerX}" cy="${mask.centerY}" rx="${rx}" ry="${ry}"/>`;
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
    const r = mask.cornerRadius || 0;
    return `<rect x="${x}" y="${y}" width="${w}" height="${h}"${r > 0 ? ` rx="${r}" ry="${r}"` : ""}/>`;
  }
  const pts = mask.points || [];
  const hasHandles = pts.some((p) => p.handleIn || p.handleOut);
  const expansion = mask.expansion || 0;
  if (expansion > 0) {
    // Dilation: fill ∪ round-join stroke of width 2e is the EXACT disc
    // dilation of the shape — identical to the native SDF `d - e`.
    const flat = hasHandles ? flattenMaskPoints(pts) : pts.map((p) => ({ x: p.x, y: p.y }));
    const d = `M ${flat.map((p) => `${p.x} ${p.y}`).join(" L ")} Z`;
    return `<path d="${d}" stroke-width="${expansion * 2}" stroke-linejoin="round" stroke-linecap="round"/>`;
  }
  if (expansion < 0) {
    // Erosion: miter vertex offset (native SDF `d - e` shrinks by |e|).
    const flat = hasHandles ? flattenMaskPoints(pts) : pts.map((p) => ({ x: p.x, y: p.y }));
    const eroded = erodePolygon(flat, -expansion);
    return eroded ? `<polygon points="${eroded.map((p) => `${p.x} ${p.y}`).join(" ")}"/>` : "";
  }
  if (hasHandles) {
    let d = `M ${pts[0].x} ${pts[0].y}`;
    for (let k = 1; k < pts.length; k++) {
      const prev = pts[k - 1];
      const curr = pts[k];
      const cp1 = prev.handleOut || prev;
      const cp2 = curr.handleIn || curr;
      if (prev.handleOut || curr.handleIn) {
        d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${curr.x} ${curr.y}`;
      } else {
        d += ` L ${curr.x} ${curr.y}`;
      }
    }
    const last = pts[pts.length - 1];
    const first = pts[0];
    const cp1 = last.handleOut || last;
    const cp2 = first.handleIn || first;
    if (last.handleOut || first.handleIn) {
      d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${first.x} ${first.y}`;
    }
    d += " Z";
    return `<path d="${d}"/>`;
  }
  return `<polygon points="${pts.map((p) => `${p.x} ${p.y}`).join(" ")}"/>`;
}

export interface MaskStackBuildOptions {
  /**
   * Resolve a matte entry to an embedded PNG data URL. `null`/`undefined`
   * renders the loading/missing placeholder (coverage 0), never a stale frame.
   */
  matteHref?: (mask: Mask, index: number) => string | null | undefined;
}

/**
 * Build the ordered layer fragments for a stack. Pure: the caller decides
 * which matte URLs exist; every other decision matches the Rust evaluator.
 */
export function buildMaskStackRender(
  masks: Mask[],
  width: number,
  height: number,
  maskId: string,
  opts: MaskStackBuildOptions = {},
): MaskStackRender {
  const enabled = masks.filter(isMaskEnabled);
  if (enabled.length === 0) return { layers: [], seedWhite: false, hasMatte: false, maskId };

  const firstMode = enabled[0].combine ?? "lighten";
  const seedWhite = firstMode === "subtract" || firstMode === "intersect" || firstMode === "darken";

  const layers: MaskLayerRender[] = [];
  let hasMatte = false;
  enabled.forEach((mask, i) => {
    const mode: MaskCombineMode = mask.combine ?? "lighten";
    if (mode === "none") return;
    const subtract = mode === "subtract";
    const maskOpacity = (mask.opacity ?? 100) / 100;
    const g = Math.round((1 - maskOpacity) * 255);
    const matte = isMatteMask(mask);
    hasMatte = hasMatte || matte;
    const feather = matte ? 0 : mask.feather || 0;
    const filterId = `${maskId}-m${i}-blur`;

    let shape: string;
    if (matte) {
      const href = opts.matteHref?.(mask, i);
      shape = href
        ? `<image href="${href}" x="0" y="0" width="${width}" height="${height}" preserveAspectRatio="none"/>`
        : `<rect width="${width}" height="${height}" fill="${constantFill(placeholderLuminance(mask, subtract))}"/>`;
    } else {
      shape = geometryShape(mask);
    }

    const blurredShape = feather > 0 ? `<g filter="url(#${filterId})">${shape}</g>` : shape;
    const outsideLum = mask.inverted ? "white" : `rgb(${g},${g},${g})`;
    const insideLum = mask.inverted ? `rgb(${g},${g},${g})` : "white";
    const complement = (lum: string) =>
      lum === "white" ? "rgb(0,0,0)" : `rgb(${255 - g},${255 - g},${255 - g})`;
    const rectFill = subtract ? complement(outsideLum) : outsideLum;
    const shapeFill = subtract ? complement(insideLum) : insideLum;
    const filterDef =
      feather > 0
        ? `<filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur in="SourceGraphic" stdDeviation="${feather / 2}"/></filter>`
        : "";
    const shapeWithFill = matte
      ? shape
      : blurredShape
          .replace(/^<(\w+)/, `<$1 fill="${shapeFill}"`)
          // Dilated shapes carry a stroke-width (the round-join stroke IS the
          // dilation) — it must be painted with the same luminance as the fill.
          .replace("stroke-width=", `stroke="${shapeFill}" stroke-width=`);

    layers.push({
      index: i,
      mode,
      body: `<g style="mix-blend-mode: ${BLEND_BY_MODE[mode]}"><rect width="${width}" height="${height}" fill="${rectFill}"/>${shapeWithFill}</g>`,
      filterDef,
      hasMatte: matte,
    });
  });

  return { layers, seedWhite, hasMatte, maskId };
}

/** Serialize the stack to the inline SVG used as a CSS mask. */
export function maskStackToSvg(
  stack: MaskStackRender,
  width: number,
  height: number,
): string | null {
  if (stack.layers.length === 0) return null;
  const maskId = stack.maskId;
  const layers = stack.layers.map((l) => l.body).join("");
  const defs = stack.layers.map((l) => l.filterDef).join("");
  return `
    <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
      <defs>${defs}<mask id="${maskId}-union">
        <rect width="${width}" height="${height}" fill="${stack.seedWhite ? "white" : "black"}"/>
        ${layers}
      </mask></defs>
      <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-union)"/>
    </svg>
  `.trim().replace(/\s+/g, " ");
}

/** CSS style for a serialized stack. Empty object when nothing is enabled. */
export function maskSvgToCss(svg: string | null, width: number, height: number): MaskStyleCss {
  if (!svg) return {};
  return {
    maskImage: `url("data:image/svg+xml,${encodeURIComponent(svg)}")`,
    maskSize: `${width}px ${height}px`,
    maskPosition: "0 0",
    maskRepeat: "no-repeat",
  };
}

/**
 * Backwards-compatible entry point. Without matte entries the produced SVG is
 * byte-identical to the previous implementation.
 */
export function getCombinedMaskStyle(
  masks: Mask[],
  width: number,
  height: number,
  maskId: string,
  opts: MaskStackBuildOptions = {},
): MaskStyleCss {
  const stack = buildMaskStackRender(masks, width, height, maskId, opts);
  return maskSvgToCss(maskStackToSvg(stack, width, height), width, height);
}
