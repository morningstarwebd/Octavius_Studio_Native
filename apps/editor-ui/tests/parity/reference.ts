/** Independent per-pixel reference: the canonical native mask stack. */
import type { Mask, MaskCombineMode } from "../../src/features/editor/engine/engine-core";
import { H, SETS, W } from "./fixtures";

function bilinear(alpha: Uint8Array, aw: number, ah: number, x: number, y: number): number {
  const sx = ((x + 0.5) * aw) / W - 0.5;
  const sy = ((y + 0.5) * ah) / H - 0.5;
  const x0 = Math.floor(sx);
  const y0 = Math.floor(sy);
  const fx = sx - x0;
  const fy = sy - y0;
  const at = (ix: number, iy: number) =>
    alpha[Math.min(ah - 1, Math.max(0, iy)) * aw + Math.min(aw - 1, Math.max(0, ix))] / 255;
  const a = at(x0, y0) * (1 - fx) + at(x0 + 1, y0) * fx;
  const b = at(x0, y0 + 1) * (1 - fx) + at(x0 + 1, y0 + 1) * fx;
  return a * (1 - fy) + b * fy;
}

function matteCoverage(setId: string, x: number, y: number): number {
  const s = SETS[setId];
  return s.w === W && s.h === H ? s.alpha[y * W + x] / 255 : bilinear(s.alpha, s.w, s.h, x, y);
}

/**
 * Native `apply_mask_semantics`. This is the layer's *mask value*; the SVG
 * additionally paints `1 - value` for subtract layers because the document
 * blend mode is multiply — the compose fold below performs that step, so the
 * reference must feed the un-complemented value here.
 */
export function applySemantics(c: number, over: Partial<Mask>): number {
  const alphaInv = over.matteAlpha === "inverted";
  const s = alphaInv ? 1 - c : c;
  const p = (over.opacity ?? 100) / 100;
  return over.inverted ? 1 - s * p : 1 - (1 - s) * p;
}

export function combine(a: number, m: number, mode: MaskCombineMode): number {
  switch (mode) {
    case "add":
      return a + m - a * m;
    case "subtract":
      return a * (1 - m);
    case "intersect":
      return a * m;
    case "lighten":
      return Math.max(a, m);
    case "darken":
      return Math.min(a, m);
    case "difference":
      return a + m - 2 * a * m;
    default:
      return m;
  }
}

export interface Layer {
  mode: MaskCombineMode;
  coverage: (x: number, y: number) => number;
  /** Pixels where rasterization is expected to differ (anti-aliasing). */
  ignore?: (x: number, y: number) => boolean;
}

export interface Scenario {
  name: string;
  masks: Mask[];
  layers: Layer[];
  /** Serialized stack SVG (filled in by the scenario builder). */
  svg: string;
  /** Max |rendered - reference| in 0..255 units. */
  tolerance: number;
}

export function rectLayer(
  mode: MaskCombineMode,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
): Layer {
  return {
    mode,
    coverage: (x, y) => (x + 0.5 >= x0 && x + 0.5 <= x1 && y + 0.5 >= y0 && y + 0.5 <= y1 ? 1 : 0),
    ignore: (x, y) => {
      const px = x + 0.5;
      const py = y + 0.5;
      return (
        Math.abs(px - x0) < 2 ||
        Math.abs(px - x1) < 2 ||
        Math.abs(py - y0) < 2 ||
        Math.abs(py - y1) < 2
      );
    },
  };
}

export function matteLayer(maskDef: Mask): Layer {
  return {
    mode: maskDef.combine ?? "lighten",
    coverage: (x, y) => applySemantics(matteCoverage(maskDef.matteSetId as string, x, y), maskDef),
  };
}

export function references(scenario: Scenario): { l: Float32Array; ignore: Uint8Array } {
  const l = new Float32Array(W * H);
  const ignore = new Uint8Array(W * H);
  const first = scenario.layers[0]?.mode;
  const seed = first === "subtract" || first === "intersect" || first === "darken" ? 1 : 0;
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      let a = seed;
      for (const layer of scenario.layers) a = combine(a, layer.coverage(x, y), layer.mode);
      l[y * W + x] = a;
      if (scenario.layers.some((layer) => layer.ignore?.(x, y))) ignore[y * W + x] = 1;
    }
  }
  return { l, ignore };
}

export interface PixelStats {
  max: number;
  mean: number;
  over: number;
  n: number;
}

export function stats(rendered: number[], ref: Float32Array, ignore: Uint8Array): PixelStats {
  let max = 0;
  let sum = 0;
  let over = 0;
  let n = 0;
  for (let i = 0; i < ref.length; i++) {
    if (ignore[i]) continue;
    const d = Math.abs(rendered[i] - ref[i] * 255);
    max = Math.max(max, d);
    sum += d;
    if (d > 2) over += 1;
    n += 1;
  }
  return { max, mean: sum / n, over, n };
}
