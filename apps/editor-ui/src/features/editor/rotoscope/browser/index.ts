// Public API for the browser-native rotoscope subsystem. The panel (Phase 2) and renderer
// (Phase 3) import from here only — internal engine/worker details stay encapsulated.

export * from "./types";
export * from "./revision-chain";
export { hexToRgb, paintBrushStamp, paintStrokeLine, dilate, erode, smoothMaskEdges, getMaskCoverage, getMaskBBox, alphaToImageData } from "./mask-ops";
export { computeCoverage, computeBBox, computeIoU, detectAnomalies, compareBoundary } from "./metrics";
export { planChunks, executeChunk, DEFAULT_CHUNK_OPTIONS, type ChunkOptions, type ChunkExecutionResult } from "./chunk-scheduler";
export { runCompatCheck, type CompatReport } from "./engine/compat";
export { MediaPipeSegmentationEngine, type ResolvedBackend } from "./engine/mediapipe-engine";
export { evaluateFrame, selectBoundaryCandidate, type FrameEvaluation, type BoundaryVote } from "./engine/temporal";
export * from "./matte-store";
export { getMatteFrameByIndex, upsertMatteFrame } from "./matte-store";
export { compositeFrame, generateMaskPreview, type MaskPreviewMode, type CompositeLayer } from "./composite";
export { ClipFrameProvider } from "./frame-capture";
export { RotoscopeEngineClient, type ProcessContext, type ProcessCallbacks, type FrameProvider, DEFAULT_WASM as DEFAULT_WASM_BASE_URL, DEFAULT_MODEL as DEFAULT_SELFIE_MODEL_URL } from "./worker-client";
export { newCommandId, commandCoversFrame, applyCommand, deriveFinalMatte, scopeToIndices } from "./commands";

/** Analysis resolution = source capped at maxAnalysisWidth, rounded to even dims (MediaPipe needs even). */
export function analysisDimensions(sourceWidth: number, sourceHeight: number, maxAnalysisWidth = 1280): { width: number; height: number; scaleX: number; scaleY: number } {
  const scale = Math.min(1, maxAnalysisWidth / sourceWidth);
  const width = Math.max(2, Math.round((sourceWidth * scale) / 2) * 2);
  const height = Math.max(2, Math.round((sourceHeight * scale) / 2) * 2);
  return { width, height, scaleX: width / sourceWidth, scaleY: height / sourceHeight };
}
