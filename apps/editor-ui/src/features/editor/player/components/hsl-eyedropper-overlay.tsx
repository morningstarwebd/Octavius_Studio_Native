"use client";

import React, { useCallback, useEffect, useRef } from "react";
import { useHSLEyedropper } from "../../panels/hsl-eyedropper-context";
import { engineStore, type Project } from "../../engine/engine-core";

interface HSLEyedropperOverlayProps {
  canvasWidth: number;
  canvasHeight: number;
}

/**
 * Invisible click-capture overlay used while the HSL Secondary
 * eyedropper is active. We deliberately render no UI (no tint, no
 * reticle, no live swatch, no pinned marker) so the user sees the
 * mask result on the video itself, not extra decoration on top of it.
 * Escape still cancels; clicks still sample the underlying pixel and
 * dispatch the new H/S/L range into the targeted effect.
 */
export const HSLEyedropperOverlay: React.FC<HSLEyedropperOverlayProps> = ({
  canvasWidth,
  canvasHeight,
}) => {
  const eyedropper = useHSLEyedropper();
  const overlayRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!eyedropper.active) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        eyedropper.cancel();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [eyedropper.active, eyedropper]);

  const handleClick = useCallback(
    async (e: React.MouseEvent<HTMLDivElement>) => {
      if (!eyedropper.active || !eyedropper.target) return;
      e.preventDefault();
      e.stopPropagation();

      const rect = overlayRef.current?.getBoundingClientRect();
      if (!rect) return;
      const clickX = e.clientX - rect.left;
      const clickY = e.clientY - rect.top;
      const nx = Math.max(0, Math.min(1, clickX / rect.width));
      const ny = Math.max(0, Math.min(1, clickY / rect.height));

      const sample = await samplePixelAt(nx, ny);
      if (!sample) return;

      const result = eyedropper.apply(sample.r, sample.g, sample.b);
      if (result) {
        const { clipId, effectId } = eyedropper.target;
        const state = engineStore.getState() as Project;
        const clip = state.clips[clipId];
        if (clip) {
          const existing = (clip.appliedEffects ?? []).find(
            (eff: any) => eff.id === effectId,
          );
          if (existing) {
            const existingHsl: any = existing.params?.hslSecondary ?? {};
            const existingKey: any = existingHsl.key ?? {};
            const existingCorrection: any = existingHsl.correction ?? {};
            const existingSelector: any = existingHsl.selector ?? {};

            let finalHueRange = result.hueRange;
            let finalSatRange = result.saturationRange;
            let finalLumaRange = result.lumaRange;

            if (eyedropper.mode === "add") {
              const oldH = existingSelector.hueRange ?? { min: 0, max: 360 };
              const oldS = existingSelector.saturationRange ?? { min: 0, max: 100 };
              const oldL = existingSelector.lumaRange ?? { min: 0, max: 100 };
              finalHueRange = {
                min: Math.min(oldH.min, result.hueRange.min),
                max: Math.max(oldH.max, result.hueRange.max),
              };
              finalSatRange = {
                min: Math.min(oldS.min, result.saturationRange.min),
                max: Math.max(oldS.max, result.saturationRange.max),
              };
              finalLumaRange = {
                min: Math.min(oldL.min, result.lumaRange.min),
                max: Math.max(oldL.max, result.lumaRange.max),
              };
            } else if (eyedropper.mode === "remove") {
              const oldH = existingSelector.hueRange ?? { min: 0, max: 360 };
              const oldS = existingSelector.saturationRange ?? { min: 0, max: 100 };
              const oldL = existingSelector.lumaRange ?? { min: 0, max: 100 };
              finalHueRange = {
                min: Math.max(oldH.min, result.hueRange.min),
                max: Math.min(oldH.max, result.hueRange.max),
              };
              finalSatRange = {
                min: Math.max(oldS.min, result.saturationRange.min),
                max: Math.min(oldS.max, result.saturationRange.max),
              };
              finalLumaRange = {
                min: Math.max(oldL.min, result.lumaRange.min),
                max: Math.min(oldL.max, result.lumaRange.max),
              };
            }

            const newHsl: any = {
              ...existingHsl,
              selector: {
                ...existingSelector,
                hueRange: finalHueRange,
                saturationRange: finalSatRange,
                lumaRange: finalLumaRange,
              },
            };
            if (result.setColor !== undefined) {
              newHsl.key = { ...existingKey, setColor: result.setColor };
            } else if (result.addColors !== undefined) {
              const prev = existingKey.addColors ?? [];
              newHsl.key = { ...existingKey, addColors: [...prev, ...result.addColors] };
            } else if (result.removeColors !== undefined) {
              const prev = existingKey.removeColors ?? [];
              newHsl.key = { ...existingKey, removeColors: [...prev, ...result.removeColors] };
            }
            newHsl.correction = {
              ...existingCorrection,
              showMask: true,
              colorOrGray: "gray",
            };
            newHsl.refine = existingHsl.refine ?? { denoise: 0, blur: 0 };
            newHsl.enabled = existingHsl.enabled ?? true;

            const params: Record<string, any> = { hslSecondary: newHsl };
            engineStore.dispatch({
              type: "UPDATE_EFFECT",
              payload: { clipId, effectId, params },
            });
          }
        }
      }
    },
    [eyedropper],
  );

  if (!eyedropper.active) return null;

  return (
    <div
      ref={overlayRef}
      onClick={handleClick}
      style={{
        position: "absolute",
        left: 0,
        top: 0,
        width: canvasWidth,
        height: canvasHeight,
        zIndex: 9999,
        cursor: "crosshair",
        background: "transparent",
        pointerEvents: "auto",
      }}
      title="Click to sample color. Esc to cancel."
    />
  );
};

async function samplePixelAt(
  nx: number,
  ny: number,
): Promise<{ r: number; g: number; b: number } | null> {
  // Phase 1: sample the native delivered frame first. The old scan below
  // cannot see the native monitor at all — `getContext("2d")` on the
  // WebGL2 shared canvas returns null, and `preserveDrawingBuffer: false`
  // means even a same-canvas readback is impossible.
  try {
    const { readLatestNativeFrame, sampleNativePixel } = await import(
      "@/features/editor/preview-readback/preview-readback"
    );
    const frame = await readLatestNativeFrame();
    if (frame) {
      const pixel = sampleNativePixel(frame, nx, ny);
      if (pixel) return pixel;
    }
  } catch {
    // Fall through to the DOM scan — readback is best-effort here.
  }
  const videos = Array.from(document.querySelectorAll("video")) as HTMLVideoElement[];
  for (const v of videos) {
    if (v.readyState < 2) continue;
    const rect = v.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) continue;
    if (rect.bottom < 0 || rect.right < 0) continue;
    if (rect.top > window.innerHeight || rect.left > window.innerWidth) continue;
    try {
      const c = document.createElement("canvas");
      c.width = 1;
      c.height = 1;
      const ctx = c.getContext("2d", { willReadFrequently: true });
      if (!ctx) continue;
      const sx = Math.floor(nx * v.videoWidth);
      const sy = Math.floor(ny * v.videoHeight);
      ctx.drawImage(v, sx, sy, 1, 1, 0, 0, 1, 1);
      const data = ctx.getImageData(0, 0, 1, 1).data;
      return { r: data[0], g: data[1], b: data[2] };
    } catch {
      continue;
    }
  }
  const canvases = Array.from(document.querySelectorAll("canvas")) as HTMLCanvasElement[];
  for (const c of canvases) {
    if (c.width === 0 || c.height === 0) continue;
    const rect = c.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) continue;
    if (rect.bottom < 0 || rect.right < 0) continue;
    if (rect.top > window.innerHeight || rect.left > window.innerWidth) continue;
    try {
      const ctx = c.getContext("2d", { willReadFrequently: true });
      if (!ctx) continue;
      const sx = Math.floor(nx * c.width);
      const sy = Math.floor(ny * c.height);
      const data = ctx.getImageData(sx, sy, 1, 1).data;
      return { r: data[0], g: data[1], b: data[2] };
    } catch {
      continue;
    }
  }
  return null;
}