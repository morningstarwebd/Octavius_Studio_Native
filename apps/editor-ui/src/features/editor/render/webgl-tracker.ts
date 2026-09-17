/**
 * render/webgl-tracker.ts
 * ─────────────────────────────────────────────────────────────
 * WebGL resource lifecycle tracking, operation-scoped error
 * checking, shader compilation diagnostics, and context loss
 * detection.
 *
 * Instead of periodic `gl.getError()` polling (which consumes the
 * error flag), wraps critical WebGL operations in diagnostic helpers
 * that log on failure.
 *
 * Usage:
 *   import { webglTracker } from "./webgl-tracker";
 *   webglTracker.trackCreate("texture", "backend");
 *   webglTracker.trackDelete("texture", "backend");
 */

import { diagnostics, DiagLevel, getDiagLevel } from "./diagnostics";
import type { ResourceCounters, DrawCallStats } from "./diagnostics";

// ─────────────────────────────────────────────────────────────
// TYPES
// ─────────────────────────────────────────────────────────────

export interface ContextInfo {
  gl: WebGLRenderingContext | WebGL2RenderingContext;
  canvas: HTMLCanvasElement;
  label: string;
}

// ─────────────────────────────────────────────────────────────
// RESOURCE COUNTERS
// ─────────────────────────────────────────────────────────────

type ResourceKind = "textures" | "framebuffers" | "programs" | "buffers" | "vaos" | "shaders";

const countersByContext = new Map<string, Record<ResourceKind, ResourceCounters>>();

function getCounters(contextLabel: string): Record<ResourceKind, ResourceCounters> {
  if (!countersByContext.has(contextLabel)) {
    countersByContext.set(contextLabel, {
      textures: { created: 0, deleted: 0, alive: 0 },
      framebuffers: { created: 0, deleted: 0, alive: 0 },
      programs: { created: 0, deleted: 0, alive: 0 },
      buffers: { created: 0, deleted: 0, alive: 0 },
      vaos: { created: 0, deleted: 0, alive: 0 },
      shaders: { created: 0, deleted: 0, alive: 0 },
    });
  }
  return countersByContext.get(contextLabel)!;
}

function trackCreate(kind: ResourceKind, contextLabel: string): void {
  const c = getCounters(contextLabel)[kind];
  c.created++;
  c.alive++;
}

function trackDelete(kind: ResourceKind, contextLabel: string): void {
  const c = getCounters(contextLabel)[kind];
  c.deleted++;
  c.alive = Math.max(0, c.alive - 1);
}

// ─────────────────────────────────────────────────────────────
// DRAW CALL TRACKING (FULL level)
// ─────────────────────────────────────────────────────────────

const drawCallStats: DrawCallStats = {
  drawArrays: 0,
  drawElements: 0,
  fboBinds: 0,
  textureBinds: 0,
  viewportChanges: 0,
  programSwitches: 0,
};

let drawCallsActive = false;
let drawCallsActiveSince = 0;

function resetDrawCalls(): void {
  drawCallStats.drawArrays = 0;
  drawCallStats.drawElements = 0;
  drawCallStats.fboBinds = 0;
  drawCallStats.textureBinds = 0;
  drawCallStats.viewportChanges = 0;
  drawCallStats.programSwitches = 0;
}

function incrementDrawCalls(): void {
  drawCallsActive = true;
  drawCallsActiveSince = performance.now();
}

// ─────────────────────────────────────────────────────────────
// WEBGL CONTEXT REGISTRY
// ─────────────────────────────────────────────────────────────

const contexts = new Map<string, ContextInfo>();

function registerContext(info: ContextInfo): void {
  contexts.set(info.label, info);

  // Attach context loss listeners
  const { canvas, label } = info;
  canvas.addEventListener("webglcontextlost", (e) => {
    e.preventDefault();
    diagnostics.emit("webgl-context-lost", { context: label, timestamp: performance.now() });
  }, { once: true });

  canvas.addEventListener("webglcontextrestored", () => {
    diagnostics.emit("webgl-context-restored", { context: label, timestamp: performance.now() });
  }, { once: true });
}

// ─────────────────────────────────────────────────────────────
// OPERATION-SCOPED ERROR CHECKING
// ─────────────────────────────────────────────────────────────

function checkGlError(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  op: string,
  contextLabel: string,
): boolean {
  const err = gl.getError();
  if (err !== gl.NO_ERROR) {
    diagnostics.emit("webgl-op-error", {
      op,
      error: err,
      context: contextLabel,
      timestamp: performance.now(),
    });
    return false;
  }
  return true;
}

// Wrapped WebGL operations that check for errors after execution
export function checkedTexImage2D(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  ...args: Parameters<typeof gl.texImage2D>
): boolean {
  (gl.texImage2D as Function).apply(gl, args);
  return checkGlError(gl, "texImage2D", "unknown");
}

export function checkedTexSubImage2D(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  ...args: Parameters<typeof gl.texSubImage2D>
): boolean {
  (gl.texSubImage2D as Function).apply(gl, args);
  return checkGlError(gl, "texSubImage2D", "unknown");
}

export function checkedFramebufferTexture2D(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  ...args: Parameters<typeof gl.framebufferTexture2D>
): boolean {
  (gl.framebufferTexture2D as Function).apply(gl, args);
  return checkGlError(gl, "framebufferTexture2D", "unknown");
}

export function checkedDrawArrays(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  ...args: Parameters<typeof gl.drawArrays>
): boolean {
  (gl.drawArrays as Function).apply(gl, args);
  if (getDiagLevel() >= DiagLevel.FULL) {
    drawCallStats.drawArrays++;
    incrementDrawCalls();
  }
  return checkGlError(gl, "drawArrays", "unknown");
}

export function checkedDrawElements(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  ...args: Parameters<typeof gl.drawElements>
): boolean {
  (gl.drawElements as Function).apply(gl, args);
  if (getDiagLevel() >= DiagLevel.FULL) {
    drawCallStats.drawElements++;
    incrementDrawCalls();
  }
  return checkGlError(gl, "drawElements", "unknown");
}

// ─────────────────────────────────────────────────────────────
// SHADER COMPILATION / LINK DIAGNOSTICS
// ─────────────────────────────────────────────────────────────

export function checkedCompileShader(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  type: number,
  source: string,
  contextLabel: string,
): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;

  const t0 = performance.now();
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  const compileMs = performance.now() - t0;
  const compileStatus = gl.getShaderParameter(shader, gl.COMPILE_STATUS);

  // ── Chunk 0: shader compile timing (always emitted, zero behavior change) ──
  // Answers: How long does compileShader() take? Which shader stalls?
  diagnostics.emit("gpu-shader-compile-timing", {
    shaderType: type === gl.VERTEX_SHADER ? "vertex" : "fragment",
    context: contextLabel,
    compileMs: Number(compileMs.toFixed(2)),
    sourceChars: source.length,
    compileStatus: !!compileStatus,
    timestamp: performance.now(),
  });
  // Long-compile warning — the stall that first-time visitors hit
  if (compileMs > 50) {
    diagnostics.emit("gpu-shader-compile-long", {
      shaderType: type === gl.VERTEX_SHADER ? "vertex" : "fragment",
      context: contextLabel,
      compileMs: Number(compileMs.toFixed(2)),
      sourceChars: source.length,
    });
  }

  if (getDiagLevel() >= DiagLevel.VERBOSE) {
    const infoLog = gl.getShaderInfoLog(shader);
    if (!compileStatus) {
      diagnostics.emit("shader-compile-failure", {
        type: type === gl.VERTEX_SHADER ? "vertex" : "fragment",
        infoLog,
        context: contextLabel,
        timestamp: performance.now(),
      });
    }
  }

  trackCreate("shaders", contextLabel);
  return shader;
}

export function checkedLinkProgram(
  gl: WebGLRenderingContext | WebGL2RenderingContext,
  program: WebGLProgram,
  vertexShader: WebGLShader,
  fragmentShader: WebGLShader,
  contextLabel: string,
): boolean {
  const t0 = performance.now();
  gl.attachShader(program, vertexShader);
  gl.attachShader(program, fragmentShader);
  gl.linkProgram(program);
  const linkMs = performance.now() - t0;
  const linkStatus = gl.getProgramParameter(program, gl.LINK_STATUS);

  // ── Chunk 0: program link timing (always emitted, zero behavior change) ──
  // Answers: How long does linkProgram() take? Which program stalls?
  diagnostics.emit("gpu-program-link-timing", {
    context: contextLabel,
    linkMs: Number(linkMs.toFixed(2)),
    linkStatus: !!linkStatus,
    timestamp: performance.now(),
  });
  if (linkMs > 50) {
    diagnostics.emit("gpu-program-link-long", {
      context: contextLabel,
      linkMs: Number(linkMs.toFixed(2)),
    });
  }

  if (getDiagLevel() >= DiagLevel.VERBOSE) {
    const linkLog = gl.getProgramInfoLog(program);
    if (!linkStatus) {
      diagnostics.emit("program-link-failure", {
        infoLog: linkLog,
        context: contextLabel,
        timestamp: performance.now(),
      });
    }
  }

  trackCreate("programs", contextLabel);
  return true;
}

// ─────────────────────────────────────────────────────────────
// CONTEXT LOSS DETECTION (periodic check)
// ─────────────────────────────────────────────────────────────

let contextCheckInterval: ReturnType<typeof setInterval> | null = null;

function startContextLossDetection(): void {
  if (contextCheckInterval) return;
  if (getDiagLevel() < DiagLevel.BASIC) return;

  contextCheckInterval = setInterval(() => {
    contexts.forEach((info, label) => {
      const { gl } = info;
      if (gl.isContextLost()) {
        diagnostics.emit("webgl-is-context-lost", {
          context: label,
          timestamp: performance.now(),
        });
      }
    });
  }, 1000);
}

// ─────────────────────────────────────────────────────────────
// SNAPSHOT DATA PROVIDER
// ─────────────────────────────────────────────────────────────

export function getSnapshotData() {
  const gpuResources: Record<string, Record<ResourceKind, ResourceCounters>> = {};
  countersByContext.forEach((counters, label) => {
    gpuResources[label] = counters;
  });

  const webglContexts: Record<string, { lost: boolean; error: number }> = {};
  contexts.forEach((info, label) => {
    const { gl } = info;
    webglContexts[label] = {
      lost: gl.isContextLost(),
      error: gl.getError(),
    };
  });

  return {
    gpuResources,
    webglContexts,
    drawCalls: getDiagLevel() >= DiagLevel.FULL ? { ...drawCallStats } : null,
  };
}

// ─────────────────────────────────────────────────────────────
// PERIODIC RESOURCE LOGGING (VERBOSE, every 2s)
// ─────────────────────────────────────────────────────────────

let resourceLogInterval: ReturnType<typeof setInterval> | null = null;

function startResourceLogging(): void {
  if (resourceLogInterval) return;

  resourceLogInterval = setInterval(() => {
    if (getDiagLevel() < DiagLevel.VERBOSE) return;

    countersByContext.forEach((counters, label) => {
      diagnostics.emit("gpu-resources", {
        context: label,
        textures: counters.textures,
        framebuffers: counters.framebuffers,
        programs: counters.programs,
        buffers: counters.buffers,
        vaos: counters.vaos,
        shaders: counters.shaders,
      });
    });

    if (getDiagLevel() >= DiagLevel.FULL) {
      diagnostics.emit("draw-calls", { ...drawCallStats });
      resetDrawCalls();
    }

    // Check if draw calls dropped to 0 while playback is active
    if (drawCallsActive && performance.now() - drawCallsActiveSince > 500) {
      diagnostics.emit("render-stopped", {
        drawCalls: 0,
        note: "drawCalls=0 but isPlaying=true for 500ms",
      });
    }
  }, 2000);
}

// ─────────────────────────────────────────────────────────────
// PUBLIC API
// ─────────────────────────────────────────────────────────────

export const webglTracker = {
  /** Register a WebGL context for tracking */
  registerContext,

  /** Track resource creation */
  trackCreate,

  /** Track resource deletion */
  trackDelete,

  /** Checked WebGL operations (log errors) */
  checkedTexImage2D,
  checkedTexSubImage2D,
  checkedFramebufferTexture2D,
  checkedDrawArrays,
  checkedDrawElements,

  /** Shader compilation/link diagnostics */
  checkedCompileShader,
  checkedLinkProgram,

  /** Get current snapshot data */
  getSnapshotData,

  /** Start monitoring (called by diagnostics init) */
  startMonitoring(): void {
    startContextLossDetection();
    startResourceLogging();
  },

  /** Increment draw calls (for manual tracking) */
  incrementDrawCalls,

  /** Get current draw call stats */
  getDrawCallStats(): DrawCallStats {
    return { ...drawCallStats };
  },

  /** Get all counters */
  getCounters,
};
