/**
 * export-v2/index.ts — Public API
 *
 * Export V2: Remotion-based streaming export pipeline.
 *
 * The Composition is the single source of truth for all visual rendering.
 * Export captures frames from it — never re-composites.
 */

export { ExportSession } from "./export-session";
export { createRenderSession, type RenderSession } from "./render-session";
export { RenderTarget } from "./render-target";
export { RenderTargetPool } from "./render-target-pool";
export { createVideoEncoder, type VideoEncoder, type EncoderOptions } from "./video-encoder";
export { type CaptureStrategy, DomCaptureStrategy } from "./capture-strategy";
export { type FrameRenderer, RemotionPlayerRenderer } from "./frame-renderer";
export { createReadinessSignal } from "./when-rendered";
export { type Muxer, FfmpegMuxer, Mp4BoxMuxer } from "./muxer";
