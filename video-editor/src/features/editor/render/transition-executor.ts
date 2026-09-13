/**
 * transition-executor.ts
 * ─────────────────────────────────────────────────────────────
 * Executes video transitions using WebGL shaders.
 * Handles dissolve, wipe, slide, iris, and other transitions.
 */

import type { TransitionPass, RenderSize } from "./render-types";
import { createWebGLBackend, type WebGLBackend } from "./backends/webgl";

export interface TransitionInput {
  currentClip: HTMLCanvasElement | HTMLVideoElement;
  nextClip: HTMLCanvasElement | HTMLVideoElement;
}

export interface TransitionOutput {
  canvas: HTMLCanvasElement;
  progress: number;
}

export class TransitionExecutor {
  private backend: WebGLBackend | null = null;
  private canvas: HTMLCanvasElement | null = null;

  async initialize(canvas: HTMLCanvasElement): Promise<boolean> {
    this.canvas = canvas;
    this.backend = createWebGLBackend();
    return this.backend.initialize(canvas);
  }

  executeTransition(
    transition: TransitionPass,
    input: TransitionInput,
    size: RenderSize
  ): TransitionOutput {
    const resultCanvas = document.createElement("canvas");
    resultCanvas.width = size.width;
    resultCanvas.height = size.height;
    const ctx = resultCanvas.getContext("2d");
    
    if (!ctx) {
      return { canvas: resultCanvas, progress: transition.progress };
    }

    const progress = transition.progress;
    const easing = this.applyEasing(progress, transition.easing);

    switch (transition.transitionKind) {
      case "cross-dissolve":
      case "fade":
        this.executeDissolve(ctx, input, easing, size);
        break;
      case "slide":
        this.executeSlide(ctx, input, easing, size, transition.direction);
        break;
      case "wipe":
        this.executeWipe(ctx, input, easing, size, transition.direction);
        break;
      case "iris-round":
      case "iris-box":
      case "iris-diamond":
      case "iris-cross":
        this.executeIris(ctx, input, easing, size, transition.transitionKind);
        break;
      case "clock-wipe":
        this.executeClockWipe(ctx, input, easing, size);
        break;
      case "push":
        this.executePush(ctx, input, easing, size, transition.direction);
        break;
      case "slide-up":
      case "slide-down":
      case "slide-left":
      case "slide-right":
        this.executeSlideDirection(ctx, input, easing, size, transition.transitionKind);
        break;
      case "wipe-up":
      case "wipe-down":
      case "wipe-left":
      case "wipe-right":
        this.executeWipeDirection(ctx, input, easing, size, transition.transitionKind);
        break;
      default:
        this.executeDissolve(ctx, input, easing, size);
    }

    return { canvas: resultCanvas, progress };
  }

  private executeDissolve(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize
  ): void {
    ctx.globalAlpha = 1 - progress;
    if (input.currentClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.currentClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.currentClip, 0, 0);
    }
    
    ctx.globalAlpha = progress;
    if (input.nextClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.nextClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.nextClip, 0, 0);
    }
    
    ctx.globalAlpha = 1;
  }

  private executeSlide(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize,
    direction: string
  ): void {
    const offset = progress * size.width;
    
    ctx.save();
    ctx.translate(-offset, 0);
    if (input.currentClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.currentClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.currentClip, 0, 0);
    }
    ctx.restore();
    
    ctx.save();
    ctx.translate(size.width - offset, 0);
    if (input.nextClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.nextClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.nextClip, 0, 0);
    }
    ctx.restore();
  }

  private executeWipe(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize,
    direction: string
  ): void {
    ctx.save();
    ctx.beginPath();
    
    switch (direction) {
      case "left-to-right":
        ctx.rect(0, 0, size.width * progress, size.height);
        break;
      case "right-to-left":
        ctx.rect(size.width * (1 - progress), 0, size.width * progress, size.height);
        break;
      case "top-to-bottom":
        ctx.rect(0, 0, size.width, size.height * progress);
        break;
      case "bottom-to-top":
        ctx.rect(0, size.height * (1 - progress), size.width, size.height * progress);
        break;
      default:
        ctx.rect(0, 0, size.width * progress, size.height);
    }
    
    ctx.clip();
    
    if (input.nextClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.nextClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.nextClip, 0, 0);
    }
    
    ctx.restore();
    
    if (input.currentClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.currentClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.currentClip, 0, 0);
    }
  }

  private executeIris(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize,
    kind: string
  ): void {
    const centerX = size.width / 2;
    const centerY = size.height / 2;
    const maxRadius = Math.sqrt(centerX * centerX + centerY * centerY);
    const radius = maxRadius * progress;
    
    ctx.save();
    ctx.beginPath();
    
    switch (kind) {
      case "iris-round":
        ctx.arc(centerX, centerY, radius, 0, Math.PI * 2);
        break;
      case "iris-box":
        ctx.rect(centerX - radius, centerY - radius, radius * 2, radius * 2);
        break;
      case "iris-diamond":
        ctx.moveTo(centerX, centerY - radius);
        ctx.lineTo(centerX + radius, centerY);
        ctx.lineTo(centerX, centerY + radius);
        ctx.lineTo(centerX - radius, centerY);
        ctx.closePath();
        break;
      case "iris-cross":
        ctx.moveTo(centerX - radius, centerY);
        ctx.lineTo(centerX + radius, centerY);
        ctx.moveTo(centerX, centerY - radius);
        ctx.lineTo(centerX, centerY + radius);
        ctx.stroke();
        break;
      default:
        ctx.arc(centerX, centerY, radius, 0, Math.PI * 2);
    }
    
    ctx.clip();
    
    if (input.nextClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.nextClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.nextClip, 0, 0);
    }
    
    ctx.restore();
    
    if (input.currentClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.currentClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.currentClip, 0, 0);
    }
  }

  private executeClockWipe(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize
  ): void {
    const centerX = size.width / 2;
    const centerY = size.height / 2;
    const angle = progress * Math.PI * 2;
    
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(centerX, centerY);
    ctx.arc(centerX, centerY, Math.max(size.width, size.height), -Math.PI / 2, -Math.PI / 2 + angle);
    ctx.closePath();
    ctx.clip();
    
    if (input.nextClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.nextClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.nextClip, 0, 0);
    }
    
    ctx.restore();
    
    if (input.currentClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.currentClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.currentClip, 0, 0);
    }
  }

  private executePush(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize,
    direction: string
  ): void {
    const offset = progress * size.width;
    
    ctx.save();
    ctx.translate(-offset, 0);
    if (input.currentClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.currentClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.currentClip, 0, 0);
    }
    ctx.restore();
    
    ctx.save();
    ctx.translate(size.width - offset, 0);
    if (input.nextClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.nextClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.nextClip, 0, 0);
    }
    ctx.restore();
  }

  private executeSlideDirection(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize,
    kind: string
  ): void {
    let xOffset = 0, yOffset = 0;
    
    switch (kind) {
      case "slide-up":
        yOffset = -progress * size.height;
        break;
      case "slide-down":
        yOffset = progress * size.height;
        break;
      case "slide-left":
        xOffset = -progress * size.width;
        break;
      case "slide-right":
        xOffset = progress * size.width;
        break;
    }
    
    ctx.save();
    ctx.translate(xOffset, yOffset);
    if (input.nextClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.nextClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.nextClip, 0, 0);
    }
    ctx.restore();
    
    if (input.currentClip instanceof HTMLVideoElement) {
      ctx.drawImage(input.currentClip, 0, 0, size.width, size.height);
    } else {
      ctx.drawImage(input.currentClip, 0, 0);
    }
  }

  private executeWipeDirection(
    ctx: CanvasRenderingContext2D,
    input: TransitionInput,
    progress: number,
    size: RenderSize,
    kind: string
  ): void {
    this.executeWipe(ctx, input, progress, size, kind.replace("wipe-", ""));
  }

  private applyEasing(
    progress: number,
    easing: string
  ): number {
    switch (easing) {
      case "ease-in":
        return progress * progress;
      case "ease-out":
        return 1 - (1 - progress) * (1 - progress);
      case "ease-in-out":
        return progress < 0.5
          ? 2 * progress * progress
          : 1 - Math.pow(-2 * progress + 2, 2) / 2;
      case "ease-in-out-cubic":
        return progress < 0.5
          ? 4 * progress * progress * progress
          : 1 - Math.pow(-2 * progress + 2, 3) / 2;
      default:
        return progress;
    }
  }

  destroy(): void {
    if (this.backend) {
      this.backend.destroy();
      this.backend = null;
    }
  }
}

export const TRANSITION_DURATION_MAP: Record<string, number> = {
  "cross-dissolve": 500,
  "fade": 500,
  "dip-to-black": 750,
  "dip-to-white": 750,
  "slide": 400,
  "push": 400,
  "wipe": 500,
  "iris-round": 600,
  "iris-box": 600,
  "iris-diamond": 600,
  "iris-cross": 600,
  "clock-wipe": 500,
};

export function getDefaultTransitionDuration(kind: string): number {
  return TRANSITION_DURATION_MAP[kind] || 500;
}

export function createTransitionExecutor(): TransitionExecutor {
  return new TransitionExecutor();
}