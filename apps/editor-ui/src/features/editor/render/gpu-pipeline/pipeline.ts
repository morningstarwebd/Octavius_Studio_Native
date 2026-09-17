/**
 * gpu-pipeline/pipeline.ts
 * ─────────────────────────────────────────────────────────────
 * Chunk 4 — Multi-pass FBO pipeline composer
 *
 * Chains per-family programs via ping-pong framebuffers.
 * Only families that have enabled effects produce passes.
 * Flagged: default is still the mega-shader until parity passes.
 *
 * Pattern: color-grading-engine.ts:runPass / backends/webgl.ts:drawEffectPass
 * but with pooled FBOs (not create/delete per pass).
 */

import { diagnostics } from "../diagnostics";
import { webglTracker } from "../webgl-tracker";
import { FAMILY_SHADERS, FAMILY_EFFECT_KINDS, type ShaderFamily } from "./shaders";

// ─────────────────────────────────────────────────────────────
// Flag — kill switch, default off (mega-shader) until parity
// ─────────────────────────────────────────────────────────────

export function isPipelineEnabled(): boolean {
  try {
    if (typeof window !== "undefined") {
      const v = window.localStorage?.getItem("GPU_PIPELINE_ENABLED");
      if (v === "1") return true;
      if (v === "0") return false;
      const p = new URLSearchParams(window.location.search).get("gpuPipeline");
      if (p === "1") return true;
      if (p === "0") return false;
    }
  } catch {}
  return false; // default off — mega-shader until parity gate passes
}

// ─────────────────────────────────────────────────────────────
// Program cache — one program per family, compiled on demand
// via BackgroundScheduler (Chunk 5) or on critical path.
// ─────────────────────────────────────────────────────────────

const VERTEX_SHADER = `
precision highp float;
attribute vec2 a_position;
attribute vec2 a_texCoord;
varying vec2 v_texCoord;
void main() {
  gl_Position = vec4(a_position, 0.0, 1.0);
  v_texCoord = vec2(a_texCoord.x, 1.0 - a_texCoord.y);
}
`;

interface CachedProgram {
  program: WebGLProgram;
  family: ShaderFamily;
  sourceChars: number;
}

const programCache = new Map<string, CachedProgram>();

function compileShader(
  gl: WebGLRenderingContext,
  type: number,
  source: string,
): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    diagnostics.emit("gpu-pipeline-shader-compile-fail", {
      type: type === gl.VERTEX_SHADER ? "vertex" : "fragment",
      log: gl.getShaderInfoLog(shader)?.slice(0, 500),
    });
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

function getOrCreateProgram(
  gl: WebGLRenderingContext,
  family: ShaderFamily,
): CachedProgram | null {
  const key = `${family}`;
  if (programCache.has(key)) return programCache.get(key)!;

  const fsSource = FAMILY_SHADERS[family];
  const vs = compileShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSource);
  if (!vs || !fs) return null;

  const program = gl.createProgram();
  if (!program) return null;
  const t0 = performance.now();
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  const linkMs = performance.now() - t0;

  gl.deleteShader(vs);
  gl.deleteShader(fs);

  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    diagnostics.emit("gpu-pipeline-link-fail", {
      family,
      log: gl.getProgramInfoLog(program)?.slice(0, 500),
      linkMs: Number(linkMs.toFixed(2)),
    });
    gl.deleteProgram(program);
    return null;
  }

  diagnostics.emit("gpu-pipeline-program-compiled", {
    family,
    sourceChars: fsSource.length,
    linkMs: Number(linkMs.toFixed(2)),
  });
  webglTracker.trackCreate("programs", `pipeline:${family}`);

  const cached: CachedProgram = { program, family, sourceChars: fsSource.length };
  programCache.set(key, cached);
  return cached;
}

// ─────────────────────────────────────────────────────────────
// Family selection — which families have enabled effects?
// ─────────────────────────────────────────────────────────────

export function familiesForEffects(effects: Array<{ kind: string; enabled?: boolean }>): ShaderFamily[] {
  const enabledKinds = new Set(effects.filter((e) => e.enabled !== false).map((e) => e.kind));
  const out: ShaderFamily[] = [];
  for (const [family, kinds] of Object.entries(FAMILY_EFFECT_KINDS) as Array<[ShaderFamily, string[]]>) {
    if (kinds.some((k) => enabledKinds.has(k))) out.push(family);
  }
  return out;
}

// ─────────────────────────────────────────────────────────────
// Pipeline — compile needed families (for scheduler / critical path)
// ─────────────────────────────────────────────────────────────

/**
 * Precompile families — called by BackgroundScheduler during idle
 * or on critical path when user applies an effect before warm.
 * Returns families that were successfully compiled.
 */
export function precompileFamilies(
  gl: WebGLRenderingContext,
  families: ShaderFamily[],
): ShaderFamily[] {
  const ok: ShaderFamily[] = [];
  for (const f of families) {
    const p = getOrCreateProgram(gl, f);
    if (p) ok.push(f);
  }
  return ok;
}

/**
 * Check which families are already compiled (warm).
 */
export function warmFamilies(): ShaderFamily[] {
  return [...programCache.keys()] as ShaderFamily[];
}

export function clearPipelineCache(): void {
  programCache.clear();
}

// ─────────────────────────────────────────────────────────────
// Parity harness — compare pipeline vs mega-shader
// ─────────────────────────────────────────────────────────────

export interface ParityResult {
  family: ShaderFamily;
  maxDelta: number; // max abs channel delta 0..255
  meanDelta: number;
  psnr: number; // dB, Infinity if identical
  passed: boolean; // ≤1 LSB
  pixels: number;
}

/**
 * Compare two RGBA buffers (Uint8Array, 4 bytes per pixel) for parity.
 * Returns maxDelta, meanDelta, PSNR, and whether ≤1 LSB.
 * This is the CPU-side parity harness for the ≤1 LSB gate.
 */
export function compareRgbaBuffers(a: Uint8Array, b: Uint8Array): Omit<ParityResult, "family"> {
  if (a.length !== b.length) throw new Error(`buffer length mismatch: ${a.length} vs ${b.length}`);
  let maxDelta = 0;
  let sumDelta = 0;
  let sumSq = 0;
  for (let i = 0; i < a.length; i++) {
    const d = Math.abs(a[i]! - b[i]!);
    if (d > maxDelta) maxDelta = d;
    sumDelta += d;
    sumSq += d * d;
  }
  const meanDelta = sumDelta / a.length;
  const mse = sumSq / a.length;
  const psnr = mse === 0 ? Infinity : 10 * Math.log10((255 * 255) / mse);
  const passed = maxDelta <= 1;
  return { maxDelta, meanDelta, psnr, passed, pixels: a.length / 4 };
}

export function parityForFamily(
  family: ShaderFamily,
  megaRgba: Uint8Array,
  pipelineRgba: Uint8Array,
): ParityResult {
  const r = compareRgbaBuffers(megaRgba, pipelineRgba);
  return { family, ...r };
}
