// Compositor — ported from rotomask-web-main src/services/compositor.service.ts (MIT) and adapted
// to the editor's browser rotoscope matte format (alpha = Uint8Array, ANALYSIS resolution).
// Provides the live 3-layer composited preview and the mask-preview modes used by the panel.

export type MaskPreviewMode = "overlay" | "cutout" | "composite";

export interface CompositeLayer {
  imageData: ImageData;
  alpha?: Uint8Array;
  opacity: number;
}

const DEFAULT_OVERLAY_COLOR = { r: 0, g: 200, b: 255 };

/**
 * Composite background + effect + human layers into a single RGBA frame. Each layer may carry its
 * own matte (alpha). Mirrors rotomask-web-main's compositeFrame.
 */
export function compositeFrame(layers: CompositeLayer[], width: number, height: number): ImageData {
  const out = new ImageData(width, height);
  for (const layer of layers) {
    const src = layer.imageData.data;
    const a = layer.alpha;
    const layerOpacity = layer.opacity;
    for (let i = 0; i < width * height; i++) {
      const o4 = i * 4;
      const m = a ? (a[i] / 255) * layerOpacity : layerOpacity;
      if (m <= 0) continue;
      const inv = 1 - m;
      out.data[o4] = src[o4] * m + out.data[o4] * inv;
      out.data[o4 + 1] = src[o4 + 1] * m + out.data[o4 + 1] * inv;
      out.data[o4 + 2] = src[o4 + 2] * m + out.data[o4 + 2] * inv;
      out.data[o4 + 3] = Math.min(255, src[o4 + 3] * m + out.data[o4 + 3] * inv);
    }
  }
  return out;
}

/**
 * Render the current frame with its matte in one of three preview modes:
 *  - overlay:   source frame tinted by the mask (rotomask-web-main green/cyan)
 *  - cutout:    source frame with the matte applied as transparency
 *  - composite: masked subject over a checkerboard background
 */
export function generateMaskPreview(
  videoFrameData: ImageData,
  alpha: Uint8Array | null,
  mode: MaskPreviewMode,
  width: number,
  height: number,
  overlayColor: { r: number; g: number; b: number } = DEFAULT_OVERLAY_COLOR,
  overlayOpacity = 0.5,
): ImageData {
  const out = new ImageData(width, height);
  const src = videoFrameData.data;
  for (let i = 0; i < width * height; i++) {
    const o4 = i * 4;
    const m = alpha ? alpha[i] / 255 : 0;
    if (mode === "overlay") {
      out.data[o4] = src[o4] * (1 - overlayOpacity) + overlayColor.r * overlayOpacity * m;
      out.data[o4 + 1] = src[o4 + 1] * (1 - overlayOpacity) + overlayColor.g * overlayOpacity * m;
      out.data[o4 + 2] = src[o4 + 2] * (1 - overlayOpacity) + overlayColor.b * overlayOpacity * m;
      out.data[o4 + 3] = src[o4 + 3];
    } else if (mode === "cutout") {
      out.data[o4] = src[o4];
      out.data[o4 + 1] = src[o4 + 1];
      out.data[o4 + 2] = src[o4 + 2];
      out.data[o4 + 3] = alpha ? alpha[i] : src[o4 + 3];
    } else {
      // composite: checkerboard backdrop + masked subject
      const checker = ((Math.floor(i % width) >> 4) + (Math.floor(i / width) >> 4)) % 2 === 0 ? 200 : 150;
      const inv = 1 - m;
      out.data[o4] = src[o4] * m + checker * inv;
      out.data[o4 + 1] = src[o4 + 1] * m + checker * inv;
      out.data[o4 + 2] = src[o4 + 2] * m + checker * inv;
      out.data[o4 + 3] = 255;
    }
  }
  return out;
}
