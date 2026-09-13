/**
 * render/export/progress.ts — Export progress tracker
 *
 * Tracks export progress with rolling ETA calculation.
 * Uses a rolling average over the last 60 frame times for stable ETA.
 */

import type { ExportStage, ExportProgress } from "./types";

export class ExportProgressTracker {
  totalFrames: number;
  private startTime: number;
  private currentStage: ExportStage = "preparing";
  private currentFrame: number = 0;
  private frameTimes: number[] = [];
  private lastFrameTime: number = 0;
  private detail: string = "";

  constructor(totalFrames: number) {
    this.totalFrames = totalFrames;
    this.startTime = performance.now();
  }

  setStage(stage: ExportStage): void {
    this.currentStage = stage;
  }

  setDetail(detail: string): void {
    this.detail = detail;
  }

  updateFrame(frame: number): ExportProgress {
    const now = performance.now();
    if (this.lastFrameTime > 0) {
      this.frameTimes.push(now - this.lastFrameTime);
      if (this.frameTimes.length > 60) {
        this.frameTimes.shift();
      }
    }
    this.lastFrameTime = now;
    this.currentFrame = frame;
    return this.getProgress();
  }

  getProgress(): ExportProgress {
    const elapsedMs = performance.now() - this.startTime;
    const progress = this.totalFrames > 0 ? this.currentFrame / this.totalFrames : 0;

    let estimatedRemainingMs = 0;
    if (this.frameTimes.length > 0 && this.currentFrame > 0) {
      const avgFrameTime =
        this.frameTimes.reduce((a, b) => a + b, 0) / this.frameTimes.length;
      const remainingFrames = this.totalFrames - this.currentFrame;
      estimatedRemainingMs = avgFrameTime * remainingFrames;
    }

    return {
      stage: this.currentStage,
      progress: Math.min(1, Math.max(0, progress)),
      currentFrame: this.currentFrame,
      totalFrames: this.totalFrames,
      elapsedMs,
      estimatedRemainingMs,
      detail: this.detail,
    };
  }
}

export function formatTime(ms: number): string {
  const totalSec = Math.round(ms / 1000);
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  return `${min}:${String(sec).padStart(2, "0")}`;
}

export function formatFrame(frame: number, total: number): string {
  return `Frame ${frame} / ${total}`;
}
