/**
 * render-orchestrator.ts
 * ─────────────────────────────────────────────────────────────
 * Main orchestration layer for the render pipeline.
 * Coordinates between engine state, render graph, and backends.
 */

import { compileRenderGraph, type EngineStateSnapshot } from "./render-graph";
import { createEffectExecutor, type EffectExecutor } from "./effect-executor";
import { createTransitionEngine, TransitionEngine } from "./transition-engine";
import type {
  CompositeGraph,
  RenderSize,
  RenderBackend,
  RenderFrameResult,
  RenderNode,
} from "./render-types";
import { dbg, dbgPerfAsync, dbgThrottled } from "../utils/debug-logger";
import {
  checkpointRenderSession,
  checkpointRenderScheduler,
  checkpointRenderEvaluation,
  checkpointRenderFrame,
  checkpointRenderCompletion,
  checkpointTransition,
  isInstrumentationEnabled,
} from "./shared/pipeline-instrumentor";
import {
  transitionDebug,
  isTransitionDebugEnabled,
  FrameBudgetDetector,
  captureResourceSnapshot,
  logResourceSnapshot,
} from "./transition-debug";

export interface OrchestratorConfig {
  previewBackend: RenderBackend;
  exportBackend: RenderBackend;
  enableCaching: boolean;
  maxCacheSize: number;
  enableWorkers: boolean;
}

const DEFAULT_CONFIG: OrchestratorConfig = {
  previewBackend: "css",
  exportBackend: "webgl",
  enableCaching: true,
  maxCacheSize: 100,
  enableWorkers: true,
};

export class RenderOrchestrator {
  private config: OrchestratorConfig;
  private graph: CompositeGraph | null = null;
  private effectExecutor: EffectExecutor | null = null;
  private transitionEngine: TransitionEngine | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private isInitialized = false;
  private canvasPool: HTMLCanvasElement[] = [];
  private _renderSessionLogged = false;

  private acquireCanvas(width: number, height: number): HTMLCanvasElement {
    let canvas = this.canvasPool.pop();
    if (!canvas) {
      canvas = document.createElement("canvas");
    }
    canvas.width = width;
    canvas.height = height;
    return canvas;
  }

  private releaseCanvas(canvas: HTMLCanvasElement): void {
    if (this.canvasPool.length < 8) {
      this.canvasPool.push(canvas);
    }
  }

  constructor(config: Partial<OrchestratorConfig> = {}) {
    this.config = { ...DEFAULT_CONFIG, ...config };
  }

  async initialize(canvas: HTMLCanvasElement): Promise<boolean> {
    this.canvas = canvas;

    try {
      this.effectExecutor = createEffectExecutor();
      const effectInit = await this.effectExecutor.initialize(canvas);

      this.transitionEngine = createTransitionEngine();
      const transitionInit = await this.transitionEngine.initialize(canvas);

      this.isInitialized = effectInit && transitionInit;

      return this.isInitialized;
    } catch (error) {
      console.error("RenderOrchestrator: Failed to initialize", error);
      return false;
    }
  }

  compile(state: EngineStateSnapshot): CompositeGraph {
    const compileStart = performance.now();
    this.graph = compileRenderGraph(state, {
      previewMode: this.config.previewBackend === "css",
      maxEffectsPerPass: 8,
      enableCaching: this.config.enableCaching,
    });
    const elapsed = performance.now() - compileStart;

    dbg("render", `RenderOrchestrator.compile: DONE`, {
      graphId: this.graph.id,
      nodeCount: this.graph.nodes.size,
      passCount: this.graph.passes.length,
      mediaNodes: Array.from(this.graph.nodes.values()).filter(n => n.type === "media").length,
      effectNodes: Array.from(this.graph.nodes.values()).filter(n => n.effects.length > 0).length,
      transitionNodes: Array.from(this.graph.nodes.values()).filter(n => !!n.transition).length,
      clipIds: Array.from(this.graph.nodes.values()).filter(n => n.type === "media").map(n => n.id),
      clipTrims: Array.from(this.graph.nodes.values()).filter(n => n.type === "media").map(n => ({
        id: n.id,
        start: n.trim?.start,
        end: n.trim?.end,
        offset: n.trim?.offset,
      })),
      compileMs: elapsed.toFixed(1),
    });

    return this.graph;
  }

  async render(time: number, size: RenderSize): Promise<RenderFrameResult> {
    if (!this.graph || !this.canvas) {
      dbg("render", `RenderOrchestrator.render: NOT READY`, {
        hasGraph: !!this.graph,
        hasCanvas: !!this.canvas,
      });
      return {
        frame: null,
        backend: "css",
        metadata: { renderTime: 0, passCount: 0, cached: false },
      };
    }

    // Pipeline Instrumentation: Render Phase 1 — Session (once)
    if (isInstrumentationEnabled() && !this._renderSessionLogged) {
      checkpointRenderSession({
        timelineDuration: 0,
        fps: 30,
        renderMode: this.config.previewBackend,
        outputFrames: 0,
      });
      this._renderSessionLogged = true;
    }

    // Pipeline Instrumentation: Render Phase 2 — Frame Scheduler
    if (isInstrumentationEnabled()) {
      checkpointRenderScheduler({
        frame: Math.round(time / 33.33),
        reason: "normal-advance",
      });
    }

    const startTime = performance.now();
    const mediaNodes = Array.from(this.graph.nodes.values()).filter(n => n.type === "media");
    dbg("render", `RenderOrchestrator.render: START`, {
      time: time.toFixed(1),
      timeSec: (time / 1000).toFixed(3),
      size: `${size.width}x${size.height}`,
      nodeCount: this.graph.nodes.size,
      passCount: this.graph.passes.length,
      mediaNodeCount: mediaNodes.length,
      mediaNodeIds: mediaNodes.map(n => n.id),
      mediaNodeTrims: mediaNodes.map(n => ({
        id: n.id,
        start: n.trim?.start,
        end: n.trim?.end,
        src: n.media?.src?.substring(0, 40),
      })),
    });

    try {
      // Check for active transition at this time
      const activeTransition = this.findActiveTransition(time);
      let result: HTMLCanvasElement | null = null;

      if (activeTransition) {
        dbg("render", `RenderOrchestrator: ACTIVE TRANSITION`, {
          outgoing: activeTransition.outgoingNode.id,
          incoming: activeTransition.incomingNode.id,
          kind: activeTransition.transition.transitionKind,
          progress: activeTransition.transition.progress?.toFixed(3),
        });

        // Pipeline Instrumentation: Transition Checkpoint
        if (isInstrumentationEnabled()) {
          checkpointTransition({
            id: activeTransition.transition.transitionKind,
            discovered: true,
            evaluated: true,
            rendererEntered: false,
            frameCompleted: false,
          });
        }

        result = await this.renderTransition(activeTransition.outgoingNode, activeTransition.incomingNode, activeTransition.transition, activeTransition.transition.progress, time, size);

        // Pipeline Instrumentation: Update transition checkpoint
        if (isInstrumentationEnabled()) {
          checkpointTransition({
            id: activeTransition.transition.transitionKind,
            discovered: true,
            evaluated: true,
            rendererEntered: true,
            frameCompleted: !!result,
          });
        }
      }

      // Fall back to normal output node rendering
      if (!result) {
        const outputNode = this.findOutputNode();
        if (!outputNode) {
          dbg("render", `RenderOrchestrator: NO OUTPUT NODE FOUND`);
          throw new Error("No output node found in graph");
        }
        dbg("render", `RenderOrchestrator: rendering output node`, {
          nodeId: outputNode.id,
          nodeType: outputNode.type,
          mediaType: outputNode.media?.type,
        });
        result = await this.renderNode(outputNode, time, size);
      }

      const elapsed = performance.now() - startTime;
      if (elapsed > 16) {
        dbg("render", `RenderOrchestrator: SLOW RENDER`, {
          elapsed: elapsed.toFixed(1) + "ms",
          target: "16ms (60fps)",
        });
      }

      // Pipeline Instrumentation: Render Phase 4 & 5 — Frame Render + Completion
      if (isInstrumentationEnabled()) {
        const mediaNodes = Array.from(this.graph.nodes.values()).filter(n => n.type === "media");
        const allNodes = Array.from(this.graph.nodes.values());
        const effectNodes = allNodes.filter(n => n.effects.length > 0);
        const transitionNodes = allNodes.filter(n => !!n.transition);
        checkpointRenderEvaluation({
          frame: Math.round(time / 33.33),
          activeClips: mediaNodes.map(n => n.id),
          transitions: transitionNodes.map(n => n.id),
          effects: effectNodes.flatMap(n => n.effects.map(e => e.id)),
        });
        checkpointRenderFrame({
          frame: Math.round(time / 33.33),
          videoDrawn: result ? 1 : 0,
          effectsApplied: effectNodes.length,
          canvasOps: result ? "drawImage" : "none",
        });
        checkpointRenderCompletion({
          frame: Math.round(time / 33.33),
          renderTimeMs: elapsed,
          cacheStatus: "LIVE",
          success: !!result,
        });
      }

      return {
        frame: result,
        backend: activeTransition ? "webgl" : this.config.previewBackend,
        metadata: {
          renderTime: performance.now() - startTime,
          passCount: this.graph.passes.length,
          cached: false,
        },
      };
    } catch (error) {
      console.error("RenderOrchestrator: Render failed", error);
      dbg("render", `RenderOrchestrator: RENDER FAILED`, { error: String(error) });
      return {
        frame: null,
        backend: "css",
        metadata: {
          renderTime: performance.now() - startTime,
          passCount: 0,
          cached: false,
        },
      };
    }
  }

  /**
   * Find if a transition is active at the given time.
   * Returns the outgoing/incoming nodes and the transition pass with computed progress.
   */
  private findActiveTransition(time: number): {
    outgoingNode: RenderNode;
    incomingNode: RenderNode;
    transition: import("./render-types").TransitionPass;
  } | null {
    if (!this.graph) return null;

    const mediaNodes = Array.from(this.graph.nodes.values()).filter(
      (n) => n.type === "media"
    );

    // Sort by clip start time
    mediaNodes.sort((a, b) => (a.trim?.start ?? 0) - (b.trim?.start ?? 0));

    for (let i = 0; i < mediaNodes.length; i++) {
      const node = mediaNodes[i];
      if (!node.transition) continue;

      const clipEnd = node.trim?.end ?? 0;
      const duration = node.transition.duration;
      const transitionStart = clipEnd - duration;
      const transitionEnd = clipEnd;

      if (time >= transitionStart && time <= transitionEnd) {
        // Find the next clip on the SAME TRACK (not just globally next)
        const nextNode = mediaNodes.find(
          (n, j) => j > i && n.trackId === node.trackId && n.type === "media"
        );
        if (!nextNode) continue;

        const progress = (time - transitionStart) / (transitionEnd - transitionStart);
        return {
          outgoingNode: node,
          incomingNode: nextNode,
          transition: { ...node.transition, progress: Math.max(0, Math.min(1, progress)) },
        };
      }
    }

    return null;
  }

  private async renderNode(
    node: RenderNode,
    time: number,
    size: RenderSize
  ): Promise<HTMLCanvasElement | null> {
    if (node.type === "media" || node.type === "effect") {
      return this.renderMediaNode(node, time, size);
    }

    return null;
  }

  /**
   * Render a transition between two clips at a given time.
   * @param outgoingNode The clip that is ending (outgoing)
   * @param incomingNode The clip that is starting (incoming)
   * @param transition The transition pass with kind, duration, easing, etc.
   * @param progress The transition progress (0-1), already computed from timeline position
   * @param time The current playback time in milliseconds
   * @param size Render dimensions
   * @returns Composited frame, or null on failure
   */
  async renderTransition(
    outgoingNode: RenderNode,
    incomingNode: RenderNode,
    transition: import("./render-types").TransitionPass,
    progress: number,
    time: number,
    size: RenderSize
  ): Promise<HTMLCanvasElement | null> {
    if (!this.transitionEngine) return null;
    const gl = this.transitionEngine.getGL();
    if (!gl) return null;

    const transitionId = `${transition.transitionKind}_${Math.round(time)}`;

    // Record render-transition-enter event
    if (isTransitionDebugEnabled()) {
      transitionDebug.recordEvent(transitionId, "render-transition-enter", time, {
        frame: Math.round(progress * 100),
        transitionKind: transition.transitionKind,
        outgoingClip: outgoingNode.id,
        incomingClip: incomingNode.id,
      });
    }

    // Create a trace for this transition render
    const trace = transitionDebug.startTransition(transitionId, {
      transitionId,
      kind: transition.transitionKind,
      clipA: outgoingNode.id,
      clipB: incomingNode.id,
      timelineMs: { start: time - (transition.duration * progress), end: time + (transition.duration * (1 - progress)) },
    });

    const budget = new FrameBudgetDetector({ fps: 30, multiplier: 2.0 });
    const frameStart = performance.now();

    // Log resource snapshot at transition start
    logResourceSnapshot(captureResourceSnapshot("transition-start"));

    trace.start("Outgoing Render");
    trace.waitingFor("Video Frame");
    const outgoingCanvas = await this.renderMediaNode(outgoingNode, time, size);
    if (!outgoingCanvas) {
      trace.end("failed", "Video frame unavailable");
      trace.printLifecycle();
      return null;
    }
    trace.end("success");

    trace.start("Outgoing Texture Upload");
    const texA = this.uploadNodeToTexture(gl, outgoingCanvas, size);
    if (!texA) {
      trace.end("failed", "Texture upload failed");
      trace.printLifecycle();
      return null;
    }
    trace.end("success");

    trace.start("Incoming Render");
    trace.waitingFor("Video Frame");
    const incomingCanvas = await this.renderMediaNode(incomingNode, time, size);
    if (!incomingCanvas) {
      trace.end("failed", "Video frame unavailable");
      trace.printLifecycle();
      return null;
    }
    trace.end("success");

    trace.start("Incoming Texture Upload");
    const texB = this.uploadNodeToTexture(gl, incomingCanvas, size);
    if (!texB) {
      trace.end("failed", "Texture upload failed");
      trace.printLifecycle();
      return null;
    }
    trace.end("success");

    // Verify transition inputs before shader execution
    trace.verifyInputs({
      "Outgoing Texture": !!texA,
      "Incoming Texture": !!texB,
      "Framebuffer": !!gl,
      "Progress": progress >= 0 && progress <= 1,
      "Resolution": size.width > 0 && size.height > 0,
    });

    trace.start("Transition Shader");
    const outputTex = this.transitionEngine.execute(
      transition.transitionKind,
      texA,
      texB,
      progress,
      size,
      transition.easing,
      transition.params ?? {}
    );

    if (!outputTex) {
      trace.end("failed", "Shader execution failed");
      trace.printLifecycle();
      return null;
    }
    trace.end("success");

    trace.start("Frame Composite");
    const result = this.readTextureToCanvas(gl, outputTex, size);
    if (!result) {
      trace.end("failed", "Read pixels failed");
      trace.printLifecycle();
      return null;
    }
    trace.end("success");

    trace.start("Frame Write");
    // Write is already done by readTextureToCanvas
    trace.end("success");

    // Record frame time and check budget
    const frameTime = performance.now() - frameStart;
    trace.recordFrame(frameTime, budget.budgetMs);
    budget.check(frameTime, trace.frameTimes.length);

    // Finish the trace and print lifecycle
    transitionDebug.endTransition(transitionId);

    // Log resource snapshot at transition end
    logResourceSnapshot(captureResourceSnapshot("transition-end"));

    // Clean up textures (not the engine's own)
    gl.deleteTexture(texA);
    gl.deleteTexture(texB);
    gl.deleteTexture(outputTex);

    return result;
  }

  /**
   * Upload a canvas to a WebGL texture.
   */
  private uploadNodeToTexture(gl: WebGL2RenderingContext, canvas: HTMLCanvasElement | null, size: RenderSize): WebGLTexture | null {
    if (!canvas) return null;
    const texture = gl.createTexture();
    if (!texture) return null;

    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

    return texture;
  }

  /**
   * Read a WebGL texture back to an HTMLCanvasElement.
   */
  private readTextureToCanvas(gl: WebGL2RenderingContext, texture: WebGLTexture, size: RenderSize): HTMLCanvasElement | null {
    const canvas = this.acquireCanvas(size.width, size.height);
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      this.releaseCanvas(canvas);
      return null;
    }

    const imageData = this.transitionEngine!.readPixels(texture, size);
    if (!imageData) {
      this.releaseCanvas(canvas);
      return null;
    }

    ctx.putImageData(imageData, 0, 0);
    return canvas;
  }

  private async renderMediaNode(
    node: RenderNode,
    time: number,
    size: RenderSize
  ): Promise<HTMLCanvasElement | null> {
    const nodeStart = performance.now();
    const canvas = this.acquireCanvas(size.width, size.height);
    const ctx = canvas.getContext("2d");

    if (!ctx || !node.media) {
      dbg("render", `renderMediaNode: SKIP (no ctx or media)`, {
        nodeId: node.id,
        hasCtx: !!ctx,
        hasMedia: !!node.media,
      });
      return canvas;
    }

    dbg("render", `renderMediaNode: START`, {
      nodeId: node.id,
      mediaType: node.media.type,
      src: node.media.src?.substring(0, 60),
      time: time.toFixed(1),
      effects: node.effects.length,
      hasTransition: !!node.transition,
    });

    if (node.media.type === "color-matte" && node.media.color) {
      ctx.fillStyle = node.media.color;
      ctx.fillRect(0, 0, size.width, size.height);
    }

    // Load actual media pixels for video/image sources
    if (node.media.type === "video" || node.media.type === "image") {
      await this.loadMediaSource(node.media, ctx, time, size);
    }

    if (node.effects.length > 0 && this.effectExecutor) {
      const effectStart = performance.now();
      const effectCanvas = this.acquireCanvas(size.width, size.height);
      const effectCtx = effectCanvas.getContext("2d");

      if (effectCtx) {
        effectCtx.drawImage(canvas, 0, 0);

        const result = this.effectExecutor.executeEffectChain(
          node.effects,
          effectCanvas,
          size,
          time
        );

        if (result) {
          ctx.drawImage(result, 0, 0);
        }
      }
      this.releaseCanvas(effectCanvas);
      dbg("render", `renderMediaNode: EFFECTS applied`, {
        nodeId: node.id,
        effectCount: node.effects.length,
        effectMs: (performance.now() - effectStart).toFixed(1),
      });
    }

    const totalMs = performance.now() - nodeStart;
    dbg("render", `renderMediaNode: DONE`, {
      nodeId: node.id,
      totalMs: totalMs.toFixed(1),
    });

    return canvas;
  }

  private videoCache = new Map<string, HTMLVideoElement>();

  private async loadMediaSource(
    media: { type: string; src?: string },
    ctx: CanvasRenderingContext2D,
    time: number,
    size: RenderSize
  ): Promise<void> {
    const src = media.src;
    if (!src) {
      dbg("render", `loadMediaSource: SKIP (no src)`, { type: media.type });
      return;
    }

    try {
      if (media.type === "video") {
        // Reuse cached <video> element per source URL to avoid
        // creating a new element per frame (memory churn).
        const cacheHit = this.videoCache.has(src);
        let video = this.videoCache.get(src);
        if (!video) {
          dbg("render", `loadMediaSource: creating NEW <video> element`, {
            src: src.substring(0, 80) + "...",
            time: time.toFixed(1),
            size: `${size.width}x${size.height}`,
            cacheSize: this.videoCache.size,
          });
          video = document.createElement("video");
          video.src = src;
          video.muted = true;
          video.preload = "auto";
          await new Promise<void>((resolve, reject) => {
            video!.onloadeddata = () => {
              dbg("render", `loadMediaSource: <video> loadeddata`, {
                src: src.substring(0, 40),
                videoWidth: video!.videoWidth,
                videoHeight: video!.videoHeight,
                duration: video!.duration?.toFixed(2),
                readyState: video!.readyState,
              });
              resolve();
            };
            video!.onerror = (e) => {
              dbg("render", `loadMediaSource: <video> ERROR`, {
                src: src.substring(0, 40),
                error: String(e),
              });
              reject(new Error("Failed to load video"));
            };
            video!.load();
          });
          this.videoCache.set(src, video);
        } else {
          dbgThrottled("render", `loadMediaSource: using CACHED <video>`, {
            src: src.substring(0, 40),
            cacheHit: true,
            videoReadyState: video.readyState,
            videoCurrentTime: video.currentTime?.toFixed(3),
          });
        }

        // Seek to correct frame — wait for actual seeked event
        // instead of a crude setTimeout(16).
        const seekStart = performance.now();
        const targetTime = time / 1000;
        const currentVideoTime = video.currentTime;
        const drift = Math.abs(currentVideoTime - targetTime);
        if (drift > 0.001) {
          dbg("render", `loadMediaSource: SEEKING video`, {
            src: src.substring(0, 40),
            from: currentVideoTime.toFixed(3),
            to: targetTime.toFixed(3),
            drift: drift.toFixed(3),
          });
          await new Promise<void>((resolve) => {
            const onSeeked = () => {
              video!.removeEventListener("seeked", onSeeked);
              resolve();
            };
            video!.addEventListener("seeked", onSeeked);
            video!.currentTime = targetTime;
            // Timeout fallback — don't wait forever
            setTimeout(() => {
              video!.removeEventListener("seeked", onSeeked);
              resolve();
            }, 200);
          });
        }
        const seekElapsed = performance.now() - seekStart;

        if (seekElapsed > 5) {
          dbg("render", `loadMediaSource: SEEK completed`, {
            seekMs: seekElapsed.toFixed(1),
            targetTime: targetTime.toFixed(3),
            actualTime: video.currentTime.toFixed(3),
            videoReadyState: video.readyState,
            src: src.substring(0, 40),
          });
        }

        ctx.drawImage(video, 0, 0, size.width, size.height);

        dbgThrottled("render", `loadMediaSource: video drawn to canvas`, {
          videoTime: video.currentTime.toFixed(3),
          readyState: video.readyState,
          canvasSize: `${size.width}x${size.height}`,
          src: src.substring(0, 40),
        });
      } else if (media.type === "image") {
        dbg("render", `loadMediaSource: loading image`, {
          src: src.substring(0, 60),
        });
        await new Promise<void>((resolve, reject) => {
          const img = new Image();
          img.onload = () => {
            ctx.drawImage(img, 0, 0, size.width, size.height);
            dbg("render", `loadMediaSource: image drawn`, {
              src: src.substring(0, 40),
              imgWidth: img.width,
              imgHeight: img.height,
            });
            resolve();
          };
          img.onerror = () => reject(new Error("Failed to load image"));
          img.src = src;
        });
      }
    } catch (error) {
      console.error("Failed to load media source:", error);
      dbg("render", `loadMediaSource: FAILED`, { error: String(error), src: src.substring(0, 40) });
    }
  }

  private findOutputNode(): RenderNode | null {
    if (!this.graph) return null;

    // First: look for an explicit output node
    const outputNodes = Array.from(this.graph.nodes.values()).filter(
      (n) => n.type === "output"
    );
    if (outputNodes.length > 0) {
      dbg("render", `findOutputNode: found output node`, { id: outputNodes[0].id });
      return outputNodes[0];
    }

    // Second: look for a composite node (aggregates multiple clips)
    const compositeNodes = Array.from(this.graph.nodes.values()).filter(
      (n) => n.type === "composite"
    );
    if (compositeNodes.length > 0) {
      dbg("render", `findOutputNode: found composite node`, { id: compositeNodes[0].id });
      return compositeNodes[0];
    }

    // Third: find the media node that appears latest in the render
    // passes (closest to the output).  The passes array is ordered
    // from input to output, so the last media node in the pass list
    // is the one closest to the output.
    const mediaNodes = Array.from(this.graph.nodes.values()).filter(
      (n) => n.type === "media"
    );
    if (mediaNodes.length === 0) return null;
    if (mediaNodes.length === 1) {
      dbg("render", `findOutputNode: single media node`, { id: mediaNodes[0].id });
      return mediaNodes[0];
    }

    // Find the last media node that appears in the render passes
    let lastMediaNodeId: string | null = null;
    for (const pass of this.graph.passes) {
      for (const node of pass.nodes ?? []) {
        if (node.type === "media") {
          lastMediaNodeId = node.id;
        }
      }
    }

    if (lastMediaNodeId) {
      const node = this.graph.nodes.get(lastMediaNodeId);
      if (node) {
        dbg("render", `findOutputNode: NO output/composite node — using last media node in pass order`, {
          totalMediaNodes: mediaNodes.length,
          chosenNodeId: node.id,
        });
        return node;
      }
    }

    // Fallback: return the last media node by insertion order
    dbg("render", `findOutputNode: NO output/composite node — using last media node (fallback)`, {
      totalMediaNodes: mediaNodes.length,
      chosenNodeId: mediaNodes[mediaNodes.length - 1].id,
    });
    return mediaNodes[mediaNodes.length - 1];
  }

  getGraph(): CompositeGraph | null {
    return this.graph;
  }

  setPreviewBackend(backend: RenderBackend): void {
    this.config.previewBackend = backend;
  }

  setExportBackend(backend: RenderBackend): void {
    this.config.exportBackend = backend;
  }

  isReady(): boolean {
    return this.isInitialized;
  }

  destroy(): void {
    if (this.effectExecutor) {
      this.effectExecutor.destroy();
      this.effectExecutor = null;
    }

    if (this.transitionEngine) {
      this.transitionEngine.destroy();
      this.transitionEngine = null;
    }

    this.graph = null;
    this.isInitialized = false;
    this._renderSessionLogged = false;
  }
}

let orchestratorInstance: RenderOrchestrator | null = null;

export function getRenderOrchestrator(
  config?: Partial<OrchestratorConfig>
): RenderOrchestrator {
  if (!orchestratorInstance) {
    orchestratorInstance = new RenderOrchestrator(config);
  }
  return orchestratorInstance;
}

export function createRenderOrchestrator(
  config?: Partial<OrchestratorConfig>
): RenderOrchestrator {
  return new RenderOrchestrator(config);
}

export { RenderOrchestrator as default };