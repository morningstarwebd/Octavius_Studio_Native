/**
 * Production adapter for the preview matte provider: frames come from the
 * rotoscope IndexedDB store (the same store the rotoscope subject path uses),
 * and luminance PNGs are baked with Canvas2D so the SVG mask stays a single
 * self-contained data URL (SVG-as-image cannot fetch blob/external URLs).
 */

import { getSet } from "../../rotoscope/browser/matte-store";
import { resolveMatteBitmap } from "../../rotoscope/render/matte-source";
import { PreviewMatteProvider, type MatteAdapter, type MatteMetaResult } from "./matte-provider";

let workCanvas: HTMLCanvasElement | null = null;

function canvasFor(width: number, height: number): HTMLCanvasElement {
  if (!workCanvas) workCanvas = document.createElement("canvas");
  if (workCanvas.width !== width) workCanvas.width = width;
  if (workCanvas.height !== height) workCanvas.height = height;
  return workCanvas;
}

export const browserMatteAdapter: MatteAdapter = {
  async loadMeta(setId: string, version: number | null): Promise<MatteMetaResult> {
    const meta = await getSet(setId);
    if (!meta) return { meta: null, status: "missing-set" };
    if (version !== null && meta.version !== version) return { meta: null, status: "version-mismatch" };
    return {
      meta: {
        fps: meta.fps,
        totalFrames: meta.totalFrames,
        analysisWidth: meta.analysisWidth,
        analysisHeight: meta.analysisHeight,
        version: meta.version,
      },
      status: "ready",
    };
  },

  async loadAlpha(setId: string, version: number, frameIndex: number): Promise<Uint8Array | null> {
    const result = await resolveMatteBitmap(setId, version, frameIndex);
    if (!result.bitmap) return null;
    const { width, height } = result.bitmap;
    const canvas = canvasFor(width, height);
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return null;
    ctx.clearRect(0, 0, width, height);
    ctx.drawImage(result.bitmap, 0, 0);
    const data = ctx.getImageData(0, 0, width, height).data;
    const alpha = new Uint8Array(width * height);
    for (let i = 0; i < alpha.length; i++) alpha[i] = data[i * 4 + 3];
    return alpha;
  },

  toDataUrl(rgba: Uint8ClampedArray, width: number, height: number): string {
    const canvas = canvasFor(width, height);
    const ctx = canvas.getContext("2d");
    if (!ctx) return "";
    const pixels = new Uint8ClampedArray(rgba.length);
    pixels.set(rgba);
    ctx.putImageData(new ImageData(pixels, width, height), 0, 0);
    return canvas.toDataURL("image/png");
  },
};

export const previewMatteProvider = new PreviewMatteProvider(browserMatteAdapter);
