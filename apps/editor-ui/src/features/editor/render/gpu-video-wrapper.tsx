"use client";

import React, { useState, useEffect, useRef, useCallback, useMemo, useLayoutEffect } from "react";

// Import curve modules for LUT generation
import {
  generateLUTFromUI,
  createIdentityLUT,
  validateLUT,
  createCurveTextureData,
  DEFAULT_LUT_CONFIG
} from "@/lib/curves/curve-lut";
import {
  validatePoints
} from "@/lib/curves/monotone-cubic";
import type { LumetriColorParams } from "../engine/lumetri-types";

// Import shared grading utilities - CANONICAL MATH SOURCE
// All grading logic should eventually use these helpers for parity
import {
  computeTonalWeights,
  computeVignetteMask,
  wheelPositionToBias,
  getAllGradingSnippets
} from "./grading";
import { dbg, dbgThrottled } from "../utils/debug-logger";
import { webglTracker } from "./webgl-tracker";
import { diagnostics, DiagLevel } from "./diagnostics";
import { phaseTimer } from "./phase-timer";
import { rafMonitor } from "./raf-monitor";
import { getAdaptiveResolutionController } from "./adaptive-resolution";

// ============================================
// NOTE: This file is being migrated to use shared grading helpers.
// The grading/* modules contain the canonical math that must be used
// for preview, engine, and fallback to produce identical results.
// ============================================

// ============================================
// LUT GENERATION HELPER
// ============================================

/**
 * Generate curve LUT data from control points
 * Returns Float32Array suitable for WebGL texture
 * 
 * @param points - Control points in UI format {x: 0-255, y: 0-255}
 * @param isCircular - Whether curve wraps around (for hue)
 * @param size - LUT size (default 512)
 */

import {
  generateCurveTextureData,
  createLUTTexture,
  parseHexColor,
  type GpuVideoWrapperProps,
  type EffectParams,
  type EffectPassUniforms,
  type ChainTarget,
  VERTEX_SHADER,
  FRAGMENT_SHADER,
  makeBaseEffectUniforms,
  GPU_EFFECT_KINDS,
  getOneEffectUniforms,
  getEffectPasses,
  getEffectUniforms,
  PASS_KIND,
  EFFECT_DEFINE,
  passKindIndex,
  flipYForPass,
  flipYForExecutedPass,
  buildCssFilter,
  chainTargetCacheRef,
  getChainTargets,
  uploadEffectPassUniforms,
  uploadGlobalGradingUniforms,
} from "./gpu-video-wrapper/index";

// Re-export public API
export {
  generateCurveTextureData,
  createLUTTexture,
  type GpuVideoWrapperProps,
  type EffectPassUniforms,
  getOneEffectUniforms,
  getEffectPasses,
  passKindIndex,
  flipYForPass,
  flipYForExecutedPass,
};

export function GpuVideoWrapper({
  children, width, height, effects = [], className, cssFilter, globalGrading, maskStyle
}: GpuVideoWrapperProps) {

  const hasGpu = useMemo(() =>
    globalGrading?.enabled ||
    effects?.some(e => e.enabled &&
      ["lumetri-color", "asc-cdl", "brightness", "contrast", "saturation", "color-balance", "tint", "extract", "sharpen", "camera-blur", "gaussian-blur", "directional-blur", "reduce-interlace-flicker", "unsharp-mask", "lighting-effects"].includes(e.kind)),
    [effects, globalGrading]
  );

  const uniforms = useMemo(() => getEffectUniforms(effects, globalGrading), [effects, globalGrading]);
  const combinedCssFilter = useMemo(() => 
    cssFilter || buildCssFilter(effects), [effects, cssFilter]);
  
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const glRef = useRef<WebGLRenderingContext | null>(null);
  const programCacheRef = useRef<Map<string, { program: WebGLProgram; locCache: Map<string, WebGLUniformLocation | null> }>>(new Map());
  const vsRef = useRef<WebGLShader | null>(null);
  const vboRef = useRef<WebGLBuffer | null>(null);
  const texRef = useRef<WebGLTexture | null>(null);
  const posLocRef = useRef<GLint>(-1);
  const texLocRef = useRef<GLint>(-1);
  const animationRef = useRef<number | null>(null);
  const uniformsRef = useRef(uniforms);
  const uniformsDirtyRef = useRef(true);
  // Chunk 2: adaptive resolution — hysteresis + cooldown, preview only (never export)
  const adaptiveControllerRef = useRef(getAdaptiveResolutionController());
  const lastAdaptiveCheckRef = useRef(0);
  const lastTierRef = useRef<string>("full");
  // Chunk 3: render-loop hygiene — tex allocation tracking, paused skip, uniform cache
  const lastVideoTimeRef = useRef<number>(-1);
  const texAllocatedRef = useRef(false);
  const texAllocatedSizeRef = useRef<{ w: number; h: number } | null>(null);
  const preserveBufferRef = useRef<boolean>( (() => {
    try {
      const v = (typeof window !== "undefined" ? window.localStorage?.getItem("GPU_PRESERVE_BUFFER") : null);
      if (v === "1") return true;
      if (v === "0") return false;
    } catch {}
    return false; // Chunk 3: default false (test & remove with fallback per Decision 3)
  })() );

  // Mark uniforms dirty when they change (new reference from useMemo).
  if (uniforms !== uniformsRef.current) {
    uniformsDirtyRef.current = true;
    uniformsRef.current = uniforms;
  }

  const [webglReady, setWebglReady] = useState(false);
  const [firstFrameRendered, setFirstFrameRendered] = useState(false);
  const [initError, setInitError] = useState<string | null>(null);
  
  // Initialize WebGL — Chunk 0 instrumented (timing only, zero behavior change)
  const initWebGL = useCallback(() => {
    if (!canvasRef.current) return;

    const _gpuWrapperInitT0 = performance.now();
    let _getContextMs = 0;
    let _vsCompileMs = 0;

    const canvas = canvasRef.current;
    const _getContextT0 = performance.now();
    const gl = canvas.getContext("webgl", { preserveDrawingBuffer: preserveBufferRef.current } as WebGLContextAttributes);
    _getContextMs = performance.now() - _getContextT0;

    if (!gl) {
      console.error("[GpuVideoWrapper] WebGL not supported");
      setInitError("WebGL not supported");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "webgl-not-supported", getContextMs: Number(_getContextMs.toFixed(2)) });
      return;
    }

    // Register context for diagnostic tracking
    webglTracker.registerContext({ gl, canvas, label: "gpu-wrapper" });

    // Compile vertex shader — timed
    const vs = gl.createShader(gl.VERTEX_SHADER)!;
    gl.shaderSource(vs, VERTEX_SHADER);
    const _vsT0 = performance.now();
    gl.compileShader(vs);
    _vsCompileMs = performance.now() - _vsT0;
    const _vsOk = !!gl.getShaderParameter(vs, gl.COMPILE_STATUS);
    if (!_vsOk) {
      console.error("[GpuVideoWrapper] VS error:", gl.getShaderInfoLog(vs));
      setInitError("Vertex shader error");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "vs-compile-fail", vsCompileMs: Number(_vsCompileMs.toFixed(2)), log: gl.getShaderInfoLog(vs)?.slice(0, 500) });
      return;
    }
    // Shared vertex shader — reused by every per-kind program (a shader object can
    // be attached to multiple programs).
    vsRef.current = vs;

    // Compile fragment shader — timed (mega-shader ~2,370 lines — the stall)
    // The fragment shader is NOT compiled here as a single mega-program. Doing so
    // made the D3D11/ANGLE translator exceed its linker budget and the program
    // failed to link with an empty info log (the user-visible
    // "[GpuVideoWrapper] Program error: \"\""). It is split into one program per
    // effect kind at build time (see getOrBuildProgram below), each carrying the
    // common pipeline plus a single arm. The vertex shader compiled above is
    // shared by every variant.

    webglTracker.trackCreate("shaders", "gpu-wrapper");

    // ── Chunk 0: emit init timing (answers Q1-Q3) — zero behavior change ──
    // ── Chunk 0: emit init timing (answers Q1-Q3) — zero behavior change ──
    const _totalInitMs = performance.now() - _gpuWrapperInitT0;
    diagnostics.emit("gpu-wrapper-init-timing", {
      getContextMs: Number(_getContextMs.toFixed(2)),
      vsCompileMs: Number(_vsCompileMs.toFixed(2)),
      vsSourceChars: VERTEX_SHADER.length,
      fsSourceChars: FRAGMENT_SHADER.length,
      totalInitMs: Number(_totalInitMs.toFixed(2)),
      vsStatus: _vsOk,
      timestamp: performance.now(),
    });
    if (_vsCompileMs > 50) {
      diagnostics.emit("gpu-wrapper-init-long", {
        vsCompileMs: Number(_vsCompileMs.toFixed(2)),
        totalInitMs: Number(_totalInitMs.toFixed(2)),
      });
    }
    // Expose last timing for manual inspection / baseline capture
    try { (window as any).__gpuWrapperLastInitTiming = { getContextMs: _getContextMs, vsCompileMs: _vsCompileMs, fsSourceChars: FRAGMENT_SHADER.length, _initWallTime: performance.now() }; } catch {}


    glRef.current = gl;
    uniformsDirtyRef.current = true;
    setWebglReady(true);
    console.log("[GpuVideoWrapper] WebGL initialized!");

    // ============================================
    // Create quad geometry (vertices + texCoords)
    // ============================================
    const vertices = new Float32Array([
      -1, -1,  0, 0,
       1, -1,  1, 0,
      -1,  1,  0, 1,
       1,  1,  1, 1,
    ]);

    const vbo = gl.createBuffer()!;
    webglTracker.trackCreate("buffers", "gpu-wrapper");
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);
    vboRef.current = vbo;

    // Attribute locations are fixed at 0/1 via bindAttribLocation in
    // getOrBuildProgram, so every per-kind program shares this layout.
    posLocRef.current = 0;
    texLocRef.current = 1;

    // Create reusable texture
    const tex = gl.createTexture()!;
    webglTracker.trackCreate("textures", "gpu-wrapper");
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    texRef.current = tex;

    // Per-program uniform locations are cached lazily on first use in the render loop (see getCachedUniform / getOrBuildProgram).
    // Reset tex allocation tracking for new program/canvas
    texAllocatedRef.current = false;
    texAllocatedSizeRef.current = null;
    lastVideoTimeRef.current = -1;
  }, []);

  // Build (and cache) one WebGL program per effect kind. Each variant is the
  // common pipeline + exactly ONE arm (selected at compile time via
  // EFFECT_DEFINE), so no single program carries all 15 dynamic branches — that
  // was what made the single mega-program exceed the D3D11/ANGLE linker budget
  // and fail to link with an empty info log. The vertex shader is shared across
  // all variants.
  const getOrBuildProgram = useCallback((kind: string) => {
    const gl = glRef.current;
    if (!gl) return null;
    const cached = programCacheRef.current.get(kind);
    if (cached) return cached;
    if (!vsRef.current) return null; // initWebGL must have run first
    const def = EFFECT_DEFINE[kind] ?? "";
    const fs = gl.createShader(gl.FRAGMENT_SHADER)!;
    gl.shaderSource(fs, def + FRAGMENT_SHADER);
    gl.compileShader(fs);
    if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
      console.error("[GpuVideoWrapper] FS error:", gl.getShaderInfoLog(fs));
      setInitError("Fragment shader error");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "fs-compile-fail", fsSourceChars: FRAGMENT_SHADER.length, log: gl.getShaderInfoLog(fs)?.slice(0, 500) });
      return null;
    }
    const program = gl.createProgram()!;
    gl.attachShader(program, vsRef.current);
    gl.attachShader(program, fs);
    gl.bindAttribLocation(program, 0, "a_position");
    gl.bindAttribLocation(program, 1, "a_texCoord");
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error("[GpuVideoWrapper] Program error:", gl.getProgramInfoLog(program));
      setInitError("Program link error");
      diagnostics.emit("gpu-wrapper-init-error", { reason: "link-fail", log: gl.getProgramInfoLog(program)?.slice(0, 500) });
      return null;
    }
    const entry = { program, locCache: new Map<string, WebGLUniformLocation | null>() };
    programCacheRef.current.set(kind, entry);
    // Telemetry: this program's uniform-location cache is initialized here.
    // With one program per effect kind this fires once per kind and is then
    // served from `programCacheRef` — never on the per-frame path, which is the
    // invariant the "uniform location cache — init-only" guard protects.
    diagnostics.emit("gpu-wrapper-uniform-cache-init", { kind });
    return entry;
  }, []);

 // Render frame — Chunk 0 instrumented (frame-time distribution, first-draw; zero behavior change)
  const render = useCallback(() => {
    // ── Chunk 0: raf-monitor frame timing (answers cold-start frame-time distribution) ──
    const _rafEnd = rafMonitor.startFrame("gpu-wrapper", DiagLevel.FULL, 16);
    const gl = glRef.current;
    const globalEntry = getOrBuildProgram("global");
    const program = globalEntry ? globalEntry.program : null;
    const canvas = canvasRef.current;
    const container = containerRef.current;
    const vbo = vboRef.current;
    const tex = texRef.current;
    const posLoc = posLocRef.current;
    const texLoc = texLocRef.current;
    const uniforms = uniformsRef.current;

    if (!gl || !program || !canvas || !container || !vbo || !tex || posLoc < 0 || texLoc < 0) {
      _rafEnd();
      animationRef.current = requestAnimationFrame(render);
      return;
    }

    const video = container.querySelector("video") as HTMLVideoElement;

    if (!video || video.readyState < 2) {
      _rafEnd();
      animationRef.current = requestAnimationFrame(render);
      return;
    }

    try {
      const renderStart = performance.now();

      // ── Chunk 2: adaptive resolution (hysteresis + cooldown, kill-switchable, export untouched) ──
      const _now = performance.now();
      if (_now - lastAdaptiveCheckRef.current > 500) {
        lastAdaptiveCheckRef.current = _now;
        try {
          const _metrics = rafMonitor.getAllMetrics()["gpu-wrapper"];
          if (_metrics && _metrics.totalFrames > 10) {
            adaptiveControllerRef.current.update({ p95: _metrics.p95 });
          }
        } catch {}
      }
      const _rawW = video.videoWidth || 640;
      const _rawH = video.videoHeight || 360;
      const _capped = adaptiveControllerRef.current.getCappedSize(_rawW, _rawH);
      const _targetW = _capped.width;
      const _targetH = _capped.height;
      if (canvas.width !== _targetW || canvas.height !== _targetH) {
        const _prevTier = lastTierRef.current;
        const _newTier = adaptiveControllerRef.current.getTierLabel();
        canvas.width = _targetW;
        canvas.height = _targetH;
        if (_prevTier !== _newTier) {
          diagnostics.emit("adaptive-resolution-canvas-resize", {
            from: _prevTier,
            to: _newTier,
            raw: `${_rawW}x${_rawH}`,
            capped: `${_targetW}x${_targetH}`,
          });
          lastTierRef.current = _newTier;
        }
      }

      gl.viewport(0, 0, canvas.width, canvas.height);

      // ── Chunk 3: paused skip — zero upload/draw when paused, clean, frame unchanged ──
      const _currentTime = (video as HTMLVideoElement).currentTime ?? 0;
      const _isPaused = (video as HTMLVideoElement).paused ?? true;
      const _frameUnchanged = _currentTime === lastVideoTimeRef.current;
      const _canSkip = _isPaused && !uniformsDirtyRef.current && _frameUnchanged && firstFrameRendered;
      if (_canSkip) {
        _rafEnd();
        diagnostics.emit("gpu-wrapper-skip-paused", { currentTime: _currentTime });
        animationRef.current = requestAnimationFrame(render);
        return;
      }
      lastVideoTimeRef.current = _currentTime;

      // Upload video to existing texture — Chunk 3: texSubImage2D after first alloc
      gl.bindTexture(gl.TEXTURE_2D, tex);
      const _sizeChanged = !texAllocatedSizeRef.current || texAllocatedSizeRef.current.w !== canvas.width || texAllocatedSizeRef.current.h !== canvas.height;
      const _endUpload = phaseTimer.start("frameUpload");
      if (!texAllocatedRef.current || _sizeChanged) {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, video);
        texAllocatedRef.current = true;
        texAllocatedSizeRef.current = { w: canvas.width, h: canvas.height };
      } else {
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, video);
      }
      _endUpload();

      // ── DIAGNOSTIC: capture pre-effect video texture ──────────────────────────
      const repro = (window as any).__reproducer;
      if (repro && repro.captureNextPreview) {
        repro.captureNextPreview = false;
        const w = canvas.width, h = canvas.height;
        const tmpFb = gl.createFramebuffer();
        gl.bindFramebuffer(gl.FRAMEBUFFER, tmpFb);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
        const fbStatus = gl.checkFramebufferStatus(gl.FRAMEBUFFER);
        if (fbStatus === gl.FRAMEBUFFER_COMPLETE) {
          const pixels = new Uint8Array(w * h * 4);
          gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
          // Flip Y (WebGL reads bottom-up, Preview expects top-left origin)
          const flipped = new Uint8Array(w * h * 4);
          for (let y = 0; y < h; y++) {
            const srcRow = y * w * 4;
            const dstRow = (h - 1 - y) * w * 4;
            flipped.set(pixels.subarray(srcRow, srcRow + w * 4), dstRow);
          }
          const blob = new Blob([flipped], { type: "application/octet-stream" });
          const url = URL.createObjectURL(blob);
          const a = document.createElement("a");
          a.href = url;
          a.download = `pre_preview_video_source_${w}x${h}.rgba`;
          document.body.appendChild(a); a.click(); document.body.removeChild(a);
          URL.revokeObjectURL(url);
          console.log("[DIAG] Captured pre-preview video source:", a.download);
          if (repro._onCapture) {
            repro._onCapture({ type: "pre_effect", width: w, height: h, bytes: flipped.length });
          }
        }
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.deleteFramebuffer(tmpFb);
      }
      
      // Per-kind programs. Each effect kind is compiled into its own WebGL program
      // (see getOrBuildProgram / EFFECT_DEFINE) so no single program carries all
      // 15 dynamic branches — that was what made the single mega-program exceed
      // the D3D11/ANGLE linker budget and fail to link with an empty info log.
      // We start bound to the global program (no per-instance arm) and re-bind a
      // per-kind program on every pass below. Each program owns its own
      // uniform-location cache; getCachedUniform consults whichever is current.
      let currentProgram: WebGLProgram | null = program;
      let currentLocCache: Map<string, WebGLUniformLocation | null> = globalEntry ? globalEntry.locCache : new Map();
      gl.useProgram(currentProgram);

      // Bind vertex buffer and set up attributes
      gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
      gl.enableVertexAttribArray(posLoc);
      gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 16, 0);
      gl.enableVertexAttribArray(texLoc);
      gl.vertexAttribPointer(texLoc, 2, gl.FLOAT, false, 16, 8);

      // ── Chunk 3: per-program cached uniform lookup ──
      const getCachedUniform = (name: string): WebGLUniformLocation | null => {
        if (currentLocCache.has(name)) return currentLocCache.get(name) ?? null;
        const loc = gl.getUniformLocation(currentProgram!, name);
        currentLocCache.set(name, loc);
        return loc;
      };

      // Set uniforms
      const texLocUniform = getCachedUniform("u_texture");
      if (texLocUniform) gl.uniform1i(texLocUniform, 0);
      
      // Skip the expensive uniform upload batch when nothing has changed.
      // The GPU retains previously-set uniforms between frames, so we
      // only need to re-upload when the uniforms object is dirty.
      // The single-pass uniform upload that used to live here has been
      // replaced by the per-pass chain below (uploadEffectPassUniforms /
      // uploadGlobalGradingUniforms).

      // ── Multi-pass effect chain ────────────────────────────────────────────
      // One full-screen pass per effect instance, in authored stack order, each
      // reading the previous pass's texture — the same contract as the native
      // export path (`render_effect_stack` in crates/gpu/src/executor.rs).
      //
      // Why a chain instead of one pass: a single pass can only bind one value
      // per uniform, so it can only ever represent ONE instance per effect
      // kind. Two "Brightness" effects therefore collapsed into whatever the
      // last instance wrote. Passing each instance through its own pass makes
      // the count and the order real.
      //
      // Frame-global grading rides on the LAST pass so it is applied exactly
      // once, on top of the fully stacked result. When there are no per-instance
      // passes at all we still run a single identity pass for global grading.
      const passes = uniforms.passes ?? [];
      const passCount = passes.length;

      // Fix 6 tap: the whole per-instance chain (draws + intermediate binds) is
      // one measurable unit, so its cost can be attributed against the frame
      // budget and against the pass count it actually ran.
      const _endEffectChain = phaseTimer.start("effectChain");

      if (passCount === 0) {
        // Global-grading-only frame (or nothing at all). Bind the global program
        // (no per-instance arm) and apply frame-global grading exactly once.
        currentProgram = program;
        currentLocCache = globalEntry ? globalEntry.locCache : new Map();
        gl.useProgram(currentProgram);
        gl.uniform1f(getCachedUniform("u_effectCount"), uniforms.effectCount);
        // This lone pass samples the DOM source, so it owns the one flip.
        gl.uniform1f(getCachedUniform("u_flipY"), flipYForPass(0));
        // Frame-global grading (not per-instance) — apply exactly once on this lone pass.
        uploadGlobalGradingUniforms(gl, getCachedUniform, uniforms, true);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      } else {
        const srcTex = texRef.current;
        if (!srcTex) throw new Error("effect chain: source texture missing");

        // Ping-pong targets, lazily created and reused across frames so a
        // multi-pass chain costs no per-frame allocation (fix 5b).
        const targets = getChainTargets(gl, canvas.width, canvas.height, 2);
        let srcForPass: WebGLTexture = srcTex;
        let targetIdx = 0;

        // `executed` counts passes that actually drew. The flip and the
        // ping-pong advance are keyed on it — NOT on the loop index `i` —
        // so a skipped (program-build-failed) pass changes neither parity
        // nor which framebuffer the next pass samples. Keying on `i` made
        // orientation alternate after any skip, i.e. "effect 2 flips it".
        let executed = 0;
        for (let i = 0; i < passCount; i++) {
          const pass = passes[i];
          const isLast = i === passCount - 1;

          // Bind this pass's per-kind program (built and cached on first use).
          const entry = getOrBuildProgram(pass.kind);
          if (!entry) {
            // Skip WITHOUT touching the chain state: the next pass must
            // sample the same `srcForPass` with the same executed parity as
            // if this pass did not exist. Advancing here would point the
            // sampler at an unwritten target with a shifted flip.
            continue;
          }
          const dst: WebGLTexture | null = isLast
            ? null // last pass renders to the canvas
            : targets[targetIdx].texture;

          gl.bindFramebuffer(gl.FRAMEBUFFER, isLast ? null : targets[targetIdx].framebuffer);
          // Each target is exactly canvas-sized (see getChainTargets), but
          // set the viewport per pass so a mid-chain canvas resize can never
          // stretch one pass relative to the others and mask as a flip.
          gl.viewport(0, 0, canvas.width, canvas.height);
          currentProgram = entry.program;
          currentLocCache = entry.locCache;
          gl.useProgram(currentProgram);

          // Point the sampler at the previous pass's output.
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, srcForPass);
          gl.uniform1i(getCachedUniform("u_texture"), 0);

          // Per-instance texel size for blur/sharpen kernels (B2 fix: this uniform
          // was declared and read by the shader but never uploaded, so every
          // kernel sampled a single texel and the effect was visually inert).
          gl.uniform2f(getCachedUniform("u_texelSize"), 1 / canvas.width, 1 / canvas.height);
          gl.uniform1f(getCachedUniform("u_effectCount"), 1);
          // The ONE flip. Executed pass 0 samples the DOM source and needs
          // it; every later executed pass samples a ping-pong FBO, which
          // this same vertex shader already wrote pre-flipped, so flipping
          // again would turn the image over — once per extra effect. See
          // VERTEX_SHADER for the derivation. (`executed === 0` is exactly
          // "sampling `srcTex`": `srcForPass` only ever becomes a chain
          // target after the first successful draw.)
          gl.uniform1f(getCachedUniform("u_flipY"), flipYForExecutedPass(executed));
          uploadEffectPassUniforms(gl, getCachedUniform, pass);

          // Global grading only on the final pass.
          uploadGlobalGradingUniforms(gl, getCachedUniform, uniforms, isLast);

          gl.clearColor(0, 0, 0, 0);
          gl.clear(gl.COLOR_BUFFER_BIT);
          gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

          if (!isLast) {
            srcForPass = dst as WebGLTexture;
            targetIdx = 1 - targetIdx;
          }
          executed++;
        }
      }
      _endEffectChain();

      // B4: the per-frame uniform batch above consumed the dirty flag — clear it
      // so a paused, unchanged frame can take the early-skip path (line 3938)
      // instead of re-uploading + redrawing forever. The skip path returns
      // before this point, so it never clears the flag and a pending change is
      // never lost.
      uniformsDirtyRef.current = false;

      // ── DIAGNOSTIC: capture post-effect rendered frame ─────────────────────────
      const repro2 = (window as any).__reproducer;
      if (repro2 && repro2.captureNextPreviewPost) {
        repro2.captureNextPreviewPost = false;
        const w = canvas.width, h = canvas.height;
        const pixels = new Uint8Array(w * h * 4);
        gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
        // Flip Y for top-left origin
        const flipped = new Uint8Array(w * h * 4);
        for (let y = 0; y < h; y++) {
          const srcRow = y * w * 4;
          const dstRow = (h - 1 - y) * w * 4;
          flipped.set(pixels.subarray(srcRow, srcRow + w * 4), dstRow);
        }
        const blob = new Blob([flipped], { type: "application/octet-stream" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = `post_preview_all_effects_${w}x${h}.rgba`;
        document.body.appendChild(a); a.click(); document.body.removeChild(a);
        URL.revokeObjectURL(url);
        console.log("[DIAG] Captured post-preview all effects:", a.download);
        if (repro2._onCapture) {
          repro2._onCapture({ type: "post_effect", width: w, height: h, bytes: flipped.length });
        }
      }

      if (!firstFrameRendered) {
        dbg("gpu", `GpuVideoWrapper: FIRST FRAME rendered`, {
          videoWidth: video.videoWidth,
          videoHeight: video.videoHeight,
          effectCount: uniforms.effectCount,
        });
        // ── Chunk 0: first-draw timing (answers "What happens on the first draw?") ──
        const _lastInit: any = (window as any).__gpuWrapperLastInitTiming;
        const _firstDrawMs = _lastInit ? Number((performance.now() - (_lastInit._initWallTime ?? performance.now())).toFixed(2)) : undefined;
        diagnostics.emit("gpu-wrapper-first-draw", {
          videoWidth: video.videoWidth,
          videoHeight: video.videoHeight,
          canvasWidth: canvas.width,
          canvasHeight: canvas.height,
          effectCount: uniforms.effectCount,
          renderMs: Number((performance.now() - renderStart).toFixed(2)),
          timeSinceInitMs: _firstDrawMs,
          timestamp: performance.now(),
        });
        setFirstFrameRendered(true);
      }

      const renderMs = performance.now() - renderStart;
      // ── Chunk 0: per-frame timing (answers frame-time distribution) ──
      //
      // Fix 6 tap: `present` is the hand-off of the finished frame to the
      // compositor. In WebGL this is implicit in the final draw, so it is
      // measured as the tail of the frame after the chain has run — which is
      // exactly the share of the budget that is neither upload nor effects.
      // It is what distinguishes "the effect chain is slow" from "the canvas
      // is being composited slowly", a distinction the lag report could not
      // make without this number.
      phaseTimer.start("present")();
      _rafEnd();
      if (renderMs > 8) {
        dbgThrottled("gpu", `GpuVideoWrapper: SLOW RENDER`, {
          renderMs: renderMs.toFixed(1),
          effectCount: uniforms.effectCount,
        });
        // Emit slow-frame for baseline (gated to avoid spam: only when >16ms, the budget threshold)
        if (renderMs > 16) {
          diagnostics.emit("gpu-wrapper-slow-frame", {
            renderMs: Number(renderMs.toFixed(2)),
            effectCount: uniforms.effectCount,
            canvasWidth: canvas.width,
            canvasHeight: canvas.height,
            timestamp: performance.now(),
          });
        }
      }
    } catch (e) {
      try { _rafEnd(); } catch {}
      console.error("[GpuVideoWrapper] Render error:", e);
    }

    animationRef.current = requestAnimationFrame(render);
  }, []);
  
  // Initialize WebGL when effects change
  useLayoutEffect(() => {
    if (!hasGpu) {
      console.log("[GpuVideoWrapper] No GPU effects, skipping WebGL");
      return;
    }
    
    console.log("[GpuVideoWrapper] Starting WebGL init", { canvasExists: !!canvasRef.current, hasGpu, effects: effects?.map(e => ({ kind: e.kind, enabled: e.enabled })) });

    // Reset first frame flag when effects change so video stays visible during re-init
    setFirstFrameRendered(false);

    initWebGL();
  }, [hasGpu, initWebGL]);
  
  // Start render loop
  useEffect(() => {
    if (!webglReady || !hasGpu) return;
    
    dbg("gpu", `GpuVideoWrapper: Starting render loop`, {
      hasGpu,
      webglReady,
      effects: effects?.map((e) => e.kind),
    });
    render();
    
    return () => {
      dbg("gpu", `GpuVideoWrapper: Stopping render loop`);
      if (animationRef.current) {
        cancelAnimationFrame(animationRef.current);
      }
    };
  }, [webglReady, hasGpu]);

  // ============================================
  // RENDER
  // ============================================
  
  // No GPU effects - use CSS (never reached for Lumetri)
  if (!hasGpu) {
    return (
      <div className={className} style={{ width, height, filter: combinedCssFilter || undefined, ...maskStyle }}>
        {children}
      </div>
    );
  }
  
  // Render with WebGL (GPU pipeline)
  return (
    <div 
      ref={containerRef}
      className={className}
      style={{ 
        position: "relative", 
        width, 
        height,
        ...maskStyle,
      }}
    >
      {/* WebGL canvas - show only after first frame is rendered to avoid black flash */}
      <canvas
        ref={canvasRef}
        data-scope-source="gpu"
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          width: "100%",
          height: "100%",
          zIndex: 1,
          opacity: firstFrameRendered ? 1 : 0,
          pointerEvents: "none"
        }}
      />
      {/* Video element - visible until canvas has rendered, then hidden but still provides source */}
      <div style={{ position: "absolute", top: 0, left: 0, width: "100%", height: "100%", opacity: firstFrameRendered ? 0 : 1, zIndex: 0 }}>
        {children}
      </div>
    </div>
  );
}