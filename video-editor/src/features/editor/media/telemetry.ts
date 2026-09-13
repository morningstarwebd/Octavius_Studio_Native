/**
 * media/telemetry.ts
 *
 * Developer instrumentation for media imports. Records timing per stage so
 * performance tuning is possible without changing the pipeline. Dev-only
 * logging; inert in production. This is instrumentation, not analytics.
 */

import type { ImportStage } from "./types";

export interface ImportTimings {
  fileId: string;
  fileName: string;
  fileSize: number;
  probeMs: number;
  persistMs: number;
  thumbnailMs: number;
  totalMs: number;
  startedAt: number;
  stages: Record<string, number>;
}

const DEBUG_IMPORT_TELEMETRY = false;

export class ImportTelemetry {
  private fileId: string;
  private fileName: string;
  private fileSize: number;
  private startedAt: number;
  private marks: Map<string, number>;
  private stageOrder: string[];

  constructor(fileId: string, fileName: string, fileSize: number) {
    this.fileId = fileId;
    this.fileName = fileName;
    this.fileSize = fileSize;
    this.startedAt = performance.now();
    this.marks = new Map();
    this.stageOrder = [];
  }

  mark(stage: ImportStage): void {
    if (!this.marks.has(stage)) {
      this.stageOrder.push(stage);
      this.marks.set(stage, performance.now());
    }
  }

  private elapsed(from: string, to: string): number {
    const a = this.marks.get(from);
    const b = this.marks.get(to);
    if (a === undefined || b === undefined) return 0;
    return Math.max(0, b - a);
  }

  finish(): ImportTimings {
    const totalMs = performance.now() - this.startedAt;
    const stages: Record<string, number> = {};
    for (const stage of this.stageOrder) {
      stages[stage] = Math.round(this.marks.get(stage) ?? 0);
    }
    const timings: ImportTimings = {
      fileId: this.fileId,
      fileName: this.fileName,
      fileSize: this.fileSize,
      probeMs: this.elapsed("probing", "metadata-ready"),
      persistMs: this.elapsed("persisting", "completed"),
      thumbnailMs: this.elapsed("thumbnail", "completed"),
      totalMs: Math.round(totalMs),
      startedAt: this.startedAt,
      stages,
    };
    if (DEBUG_IMPORT_TELEMETRY || process.env.NODE_ENV === "development") {
      console.debug(`[media-telemetry] import ${this.fileName}`, timings);
    }
    return timings;
  }
}
