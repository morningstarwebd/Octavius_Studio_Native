/**
 * render/index.ts
 * ─────────────────────────────────────────────────────────────
 * Barrel export for the render subsystem.
 * Provides a clean API for the rest of the editor to access
 * render functionality.
 */

export * from "./render-types";
export * from "./render-graph";
export * from "./render-orchestrator";
export * from "./backends/webgl";
export * from "./effect-executor";
export * from "./transition-executor";
export * from "./transition-engine";
export * from "./transition-shaders";
export * from "./frame-cache";
export * from "./media-source";

export { createWebGLBackend, WebGLBackend } from "./backends/webgl";

// NOTE: render-test.ts (browser-console debug harness) is intentionally NOT
// exported here and is excluded from typecheck via tsconfig "exclude".
// Re-add an export here only if you also re-enable it in tsconfig.json.

// GPU integration exports
// NOTE: the old `useGpuSupport` hook never existed in gpu-video-wrapper and
// had no consumers; it was removed from this barrel rather than re-exported.
export { GpuVideoWrapper } from "./gpu-video-wrapper";
export { GpuRenderer } from "./gpu-renderer";