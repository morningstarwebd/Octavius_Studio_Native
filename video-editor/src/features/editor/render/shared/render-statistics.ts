/**
 * render/shared/render-statistics.ts — Export render statistics
 *
 * Owned by ExportController. Subsystems report events.
 * Logged at export completion for profiling and regression detection.
 */

export interface RenderStatistics {
  framesRendered: number;
  nodesRendered: number;
  videoFramesDecoded: number;
  audioBuffersMixed: number;
  effectsApplied: number;
  transitionsRendered: number;
  averageFrameTimeMs: number;
  peakFrameTimeMs: number;
  totalEvaluateMs: number;
  totalResolveMs: number;
  totalRenderMs: number;
  totalEncodeMs: number;
}

export function createRenderStatistics(): RenderStatistics {
  return {
    framesRendered: 0,
    nodesRendered: 0,
    videoFramesDecoded: 0,
    audioBuffersMixed: 0,
    effectsApplied: 0,
    transitionsRendered: 0,
    averageFrameTimeMs: 0,
    peakFrameTimeMs: 0,
    totalEvaluateMs: 0,
    totalResolveMs: 0,
    totalRenderMs: 0,
    totalEncodeMs: 0,
  };
}

export function logRenderStatistics(stats: RenderStatistics): void {
  const totalPipelineMs =
    stats.totalEvaluateMs +
    stats.totalResolveMs +
    stats.totalRenderMs +
    stats.totalEncodeMs;

  console.log("[ExportStats] --- Render Statistics ---");
  console.log(`[ExportStats] Frames rendered:      ${stats.framesRendered}`);
  console.log(
    `[ExportStats] Video frames decoded:   ${stats.videoFramesDecoded}`,
  );
  console.log(
    `[ExportStats] Audio buffers mixed:    ${stats.audioBuffersMixed}`,
  );
  console.log(
    `[ExportStats] Effects applied:        ${stats.effectsApplied}`,
  );
  console.log(
    `[ExportStats] Transitions rendered:   ${stats.transitionsRendered}`,
  );
  console.log(
    `[ExportStats] Total pipeline time:    ${totalPipelineMs.toFixed(1)}ms`,
  );
  console.log(
    `[ExportStats]   Evaluate:             ${stats.totalEvaluateMs.toFixed(1)}ms`,
  );
  console.log(
    `[ExportStats]   Resolve media:        ${stats.totalResolveMs.toFixed(1)}ms`,
  );
  console.log(
    `[ExportStats]   Render:               ${stats.totalRenderMs.toFixed(1)}ms`,
  );
  console.log(
    `[ExportStats]   Encode:               ${stats.totalEncodeMs.toFixed(1)}ms`,
  );
  console.log(
    `[ExportStats] Avg frame time:         ${stats.averageFrameTimeMs.toFixed(1)}ms`,
  );
  console.log(
    `[ExportStats] Peak frame time:        ${stats.peakFrameTimeMs.toFixed(1)}ms`,
  );
}
