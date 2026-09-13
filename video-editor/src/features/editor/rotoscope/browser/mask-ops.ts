// Mask manipulation primitives — adapted from rotomask-web-main (MIT).
//
// All operate on a single-channel `Uint8Array` alpha (length === width * height), person = 255,
// at ANALYSIS resolution. Brush coordinates are normalized (0..1) and converted to analysis px.

import type { BBox } from "./types";

export function hexToRgb(hex: string): [number, number, number] {
  const h = hex.replace("#", "");
  const v = Number.parseInt(h.length === 3 ? h.split("").map((c) => c + c).join("") : h, 16);
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
}

/** Draw a soft brush stamp at normalized (nx, ny) into alpha with feathered falloff. */
export function paintBrushStamp(
  alpha: Uint8Array,
  width: number,
  height: number,
  nx: number,
  ny: number,
  brushSize: number,
  opacity: number,
  feather: number,
  erase: boolean,
): void {
  const cx = nx * width;
  const cy = ny * height;
  const radius = brushSize / 2;
  const inner = Math.max(0, radius - feather);
  const r2 = radius * radius;
  const ir2 = inner * inner;
  const minX = Math.max(0, Math.floor(cx - radius));
  const maxX = Math.min(width - 1, Math.ceil(cx + radius));
  const minY = Math.max(0, Math.floor(cy - radius));
  const maxY = Math.min(height - 1, Math.ceil(cy + radius));
  const target = erase ? 0 : 255;
  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      const dx = x - cx;
      const dy = y - cy;
      const d2 = dx * dx + dy * dy;
      if (d2 > r2) continue;
      let w = 1;
      if (feather > 0 && d2 > ir2) {
        // smooth falloff across the feather band
        const t = (Math.sqrt(d2) - inner) / Math.max(1e-6, radius - inner);
        w = 1 - t;
      }
      const i = y * width + x;
      const cur = alpha[i];
      const delta = (target - cur) * opacity * w;
      alpha[i] = Math.max(0, Math.min(255, Math.round(cur + delta)));
    }
  }
}

/** Stamp a poly-line from (ax,ay) to (bx,by) so strokes are continuous. */
export function paintStrokeLine(
  alpha: Uint8Array,
  width: number,
  height: number,
  ax: number,
  ay: number,
  bx: number,
  by: number,
  brushSize: number,
  opacity: number,
  feather: number,
  erase: boolean,
): void {
  const dx = bx - ax;
  const dy = by - ay;
  const dist = Math.hypot(dx, dy) * Math.max(width, height);
  const steps = Math.max(1, Math.ceil(dist / Math.max(1, brushSize / 2)));
  for (let s = 0; s <= steps; s++) {
    const t = s / steps;
    paintBrushStamp(alpha, width, height, ax + dx * t, ay + dy * t, brushSize, opacity, feather, erase);
  }
}

function getAt(buf: Uint8Array, w: number, x: number, y: number): number {
  if (x < 0 || y < 0 || x >= w || y >= buf.length / w) return 0;
  return buf[y * w + x] > 127 ? 255 : 0;
}

/** Binary dilation (grow). */
export function dilate(alpha: Uint8Array, width: number, height: number, radius: number): void {
  if (radius <= 0) return;
  const out = new Uint8Array(alpha.length);
  const r = Math.max(1, Math.round(radius));
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let on = alpha[y * width + x] > 127;
      if (!on) {
        for (let dy = -r; dy <= r && !on; dy++) {
          for (let dx = -r; dx <= r; dx++) {
            if (dx * dx + dy * dy > r * r) continue;
            if (getAt(alpha, width, x + dx, y + dy) > 127) {
              on = true;
              break;
            }
          }
        }
      }
      out[y * width + x] = on ? 255 : 0;
    }
  }
  alpha.set(out);
}

/** Binary erosion (shrink). */
export function erode(alpha: Uint8Array, width: number, height: number, radius: number): void {
  if (radius <= 0) return;
  const out = new Uint8Array(alpha.length);
  const r = Math.max(1, Math.round(radius));
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let on = alpha[y * width + x] > 127;
      if (on) {
        for (let dy = -r; dy <= r && on; dy++) {
          for (let dx = -r; dx <= r; dx++) {
            if (dx * dx + dy * dy > r * r) continue;
            if (getAt(alpha, width, x + dx, y + dy) === 0) {
              on = false;
              break;
            }
          }
        }
      }
      out[y * width + x] = on ? 255 : 0;
    }
  }
  alpha.set(out);
}

/** Soft edge smoothing (feather / denoise) via a small box blur on the binary mask. */
export function smoothMaskEdges(alpha: Uint8Array, width: number, height: number): void {
  const out = new Uint8Array(alpha.length);
  const r = 1;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let sum = 0;
      let n = 0;
      for (let dy = -r; dy <= r; dy++) {
        for (let dx = -r; dx <= r; dx++) {
          sum += getAt(alpha, width, x + dx, y + dy) > 127 ? 255 : 0;
          n++;
        }
      }
      out[y * width + x] = sum / n >= 127 ? 255 : 0;
    }
  }
  alpha.set(out);
}

export function getMaskCoverage(alpha: Uint8Array): number {
  let on = 0;
  for (let i = 0; i < alpha.length; i++) if (alpha[i] > 127) on++;
  return alpha.length === 0 ? 0 : on / alpha.length;
}

export function getMaskBBox(alpha: Uint8Array, width: number, height: number): BBox | null {
  let x0 = width;
  let y0 = height;
  let x1 = -1;
  let y1 = -1;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (alpha[y * width + x] > 127) {
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (y < y0) y0 = y;
        if (y > y1) y1 = y;
      }
    }
  }
  if (x1 < 0) return null;
  return { x0: x0 / width, y0: y0 / height, x1: (x1 + 1) / width, y1: (y1 + 1) / height };
}

/** Build a premultiplied RGBA ImageData (white subject) for debugging/compositing previews. */
export function alphaToImageData(alpha: Uint8Array, width: number, height: number): ImageData {
  const out = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < alpha.length; i++) {
    out[i * 4] = 255;
    out[i * 4 + 1] = 255;
    out[i * 4 + 2] = 255;
    out[i * 4 + 3] = alpha[i];
  }
  return new ImageData(out, width, height);
}
