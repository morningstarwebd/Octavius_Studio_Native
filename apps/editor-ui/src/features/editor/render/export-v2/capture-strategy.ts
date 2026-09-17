/**
 * export-v2/capture-strategy.ts
 *
 * Strategy pattern for capturing rendered frames from the renderer.
 * Separates "what rendered" from "how we capture it".
 *
 * Today: DomCaptureStrategy queries <canvas>/<video> elements from the
 *        Remotion container and draws them onto a RenderTarget.
 *
 * Future: DirectCaptureStrategy could read from an OffscreenCanvas or
 *         WebGL framebuffer without touching the DOM.
 */

import type { RenderTarget } from "./render-target";

export interface CaptureStrategy {
  capture(
    container: HTMLElement,
    target: RenderTarget,
    width: number,
    height: number,
  ): void;
}

/**
 * DOM-based capture: queries <canvas> and <video> elements from
 * the Remotion Player's container and draws them onto the target.
 *
 * This matches the existing segment-render.tsx pattern.
 */
export class DomCaptureStrategy implements CaptureStrategy {
  capture(
    container: HTMLElement,
    target: RenderTarget,
    width: number,
    height: number,
  ): void {
    target.captureFrom(container, width, height);
  }
}
