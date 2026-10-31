/** Canvas size, analysis-resolution alpha fixtures, and mask factories. */
import type { Mask, MaskCombineMode } from "../../src/features/editor/engine/engine-core";
import type { MatteAdapter, MatteMetaResult } from "../../src/features/editor/player/mask/matte-provider";
import { encodePng } from "./png";

export const W = 64;
export const H = 48;

/** Smooth ramp plus a hard disk, at analysis resolution. */
function alphaGrid(w: number, h: number, seed: number): Uint8Array {
  const g = new Uint8Array(w * h);
  const cx = w * 0.35 + seed * 2;
  const cy = h * 0.5;
  const r = Math.min(w, h) * 0.3;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const disk = (x - cx) ** 2 + (y - cy) ** 2 <= r * r ? 255 : 0;
      const ramp = Math.round(((x + y + seed) / (w + h)) * 255);
      g[y * w + x] = Math.max(disk, ramp);
    }
  }
  return g;
}

export const SETS: Record<string, { w: number; h: number; alpha: Uint8Array }> = {
  "set-8x6": { w: 8, h: 6, alpha: alphaGrid(8, 6, 1) },
  "set-64x48": { w: 64, h: 48, alpha: alphaGrid(64, 48, 3) },
  "set-8x6b": { w: 8, h: 6, alpha: alphaGrid(8, 6, 5) },
};

export class FixtureAdapter implements MatteAdapter {
  async loadMeta(setId: string): Promise<MatteMetaResult> {
    const s = SETS[setId];
    if (!s) return { meta: null, status: "missing-set" };
    return {
      meta: { fps: 24, totalFrames: 1, analysisWidth: s.w, analysisHeight: s.h, version: 1 },
      status: "ready",
    };
  }

  async loadAlpha(setId: string): Promise<Uint8Array | null> {
    return SETS[setId]?.alpha ?? null;
  }

  toDataUrl(rgba: Uint8ClampedArray, w: number, h: number): string {
    return `data:image/png;base64,${encodePng(rgba, w, h)}`;
  }
}

export function mask(over: Partial<Mask> & Pick<Mask, "id" | "type">): Mask {
  return {
    name: over.id,
    enabled: true,
    shape: "rect",
    centerX: 0,
    centerY: 0,
    radiusX: 0,
    radiusY: 0,
    x: 0,
    y: 0,
    width: 0,
    height: 0,
    cornerRadius: 0,
    points: [],
    closed: true,
    feather: 0,
    opacity: 100,
    expansion: 0,
    inverted: false,
    ...over,
  };
}

export function matteMask(
  id: string,
  setId: string,
  combine: MaskCombineMode,
  over: Partial<Mask> = {},
): Mask {
  const s = SETS[setId];
  return mask({
    id,
    type: "rectangle",
    matteSetId: setId,
    matteWidth: s.w,
    matteHeight: s.h,
    matteAlpha: "coverage",
    combine,
    ...over,
  });
}
