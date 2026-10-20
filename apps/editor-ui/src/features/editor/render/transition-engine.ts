/**
 * transition-engine.ts
 * ─────────────────────────────────────────────────────────────
 * WebGL2 transition renderer.
 *
 * Each transition is a separate GLSL shader program (lazy-compiled).
 * The engine takes two video frames and produces a composited output
 * texture via ping-pong FBO rendering.
 *
 * Performance: Reuses textures across frames to avoid GPU allocation churn.
 * Caches uniform locations per program.
 */

import type { RenderSize } from "./render-types";
import {
  TRANSITION_VERTEX_SHADER,
  getTransitionShader,
  type TransitionShaderDef,
} from "./transition-shaders";
import { webglTracker } from "./webgl-tracker";
import { TransitionTrace } from "./transition-debug";
import { applyTransitionEasing } from "../transitions/easing";
import { transitionUniformName } from "../transitions/uniform-names";

// ─────────────────────────────────────────────────────────────
// EASING FUNCTIONS (applied to progress before shader)
// ─────────────────────────────────────────────────────────────

// The canonical easing contract lives in `transitions/easing.ts`. The copy
// that used to live here used the QUADRATIC ease-in-out (`2t²`), so the
// browser preview and the native renderer computed different blend curves
// for the same transition.
const applyEasing = applyTransitionEasing;

// ─────────────────────────────────────────────────────────────
// TRANSITION ENGINE
// ─────────────────────────────────────────────────────────────

export interface TransitionEngineConfig {
  maxCacheSize?: number;
}

interface CachedUniforms {
  u_textureA: WebGLUniformLocation | null;
  u_textureB: WebGLUniformLocation | null;
  u_progress: WebGLUniformLocation | null;
  u_resolution: WebGLUniformLocation | null;
  defaults: Map<string, WebGLUniformLocation | null>;
  /**
   * Control-key → uniform location, resolved through the canonical
   * mapping. Cached because `getUniformLocation` is a driver round-trip and
   * this runs per frame per control.
   */
  controls: Map<string, WebGLUniformLocation | null>;
}

interface CompiledProgram {
  program: WebGLProgram;
  vao: WebGLVertexArrayObject;
  def: TransitionShaderDef;
  uniforms: CachedUniforms;
}

export class TransitionEngine {
  private canvas: HTMLCanvasElement | null = null;
  private gl: WebGL2RenderingContext | null = null;
  private programCache: Map<string, CompiledProgram> = new Map();
  private framebuffer: WebGLFramebuffer | null = null;
  private posBuffer: WebGLBuffer | null = null;
  private texBuffer: WebGLBuffer | null = null;
  private maxCacheSize: number;
  private blitProgram: WebGLProgram | null = null;
  private blitVAO: WebGLVertexArrayObject | null = null;
  private blitUniformTexture: WebGLUniformLocation | null = null;

  // Reusable source textures (avoid allocating ~8MB every frame)
  private sourceTextureA: WebGLTexture | null = null;
  private sourceTextureB: WebGLTexture | null = null;
  private sourceTextureInitialized = false;

  // Reusable render target
  private renderTarget: WebGLTexture | null = null;
  private renderTargetSize = { width: 0, height: 0 };

  constructor(config: TransitionEngineConfig = {}) {
    this.maxCacheSize = config.maxCacheSize ?? 200;
  }

  async initialize(canvas: HTMLCanvasElement): Promise<boolean> {
    this.canvas = canvas;

    const gl = canvas.getContext("webgl2", {
      alpha: true,
      premultipliedAlpha: false,
      preserveDrawingBuffer: true,
    });

    if (!gl) {
      console.error("TransitionEngine: WebGL2 not available");
      return false;
    }

    this.gl = gl;
    this.setupGeometry(gl);
    this.framebuffer = gl.createFramebuffer();
    webglTracker.trackCreate("framebuffers", "transition");

    // Pre-allocate reusable source textures
    this.sourceTextureA = gl.createTexture();
    this.sourceTextureB = gl.createTexture();
    webglTracker.trackCreate("textures", "transition");
    webglTracker.trackCreate("textures", "transition");
    if (!this.sourceTextureA || !this.sourceTextureB) {
      console.error("TransitionEngine: Failed to create source textures");
      return false;
    }

    return true;
  }

  // ─── GEOMETRY SETUP (fullscreen quad) ──────────────────────

  private setupGeometry(gl: WebGL2RenderingContext): void {
    const positions = new Float32Array([
      -1, -1,  1, -1,  -1, 1,
       1, -1,  1,  1,  -1, 1,
    ]);
    const texCoords = new Float32Array([
      0, 1,  1, 1,  0, 0,
      1, 1,  1, 0,  0, 0,
    ]);

    this.posBuffer = gl.createBuffer()!;
    webglTracker.trackCreate("buffers", "transition");
    gl.bindBuffer(gl.ARRAY_BUFFER, this.posBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, positions, gl.STATIC_DRAW);

    this.texBuffer = gl.createBuffer()!;
    webglTracker.trackCreate("buffers", "transition");
    gl.bindBuffer(gl.ARRAY_BUFFER, this.texBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, texCoords, gl.STATIC_DRAW);
  }

  // ─── SHADER COMPILATION ───────────────────────────────────

  private compileShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader | null {
    const shader = gl.createShader(type);
    if (!shader) return null;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      console.error("TransitionEngine shader compile error:", gl.getShaderInfoLog(shader));
      gl.deleteShader(shader);
      return null;
    }
    webglTracker.trackCreate("shaders", "transition");
    return shader;
  }

  private createProgram(gl: WebGL2RenderingContext, vertexSrc: string, fragmentSrc: string): WebGLProgram | null {
    const vs = this.compileShader(gl, gl.VERTEX_SHADER, vertexSrc);
    const fs = this.compileShader(gl, gl.FRAGMENT_SHADER, fragmentSrc);
    if (!vs || !fs) return null;

    const program = gl.createProgram();
    if (!program) return null;

    gl.attachShader(program, vs);
    gl.attachShader(program, fs);
    gl.linkProgram(program);

    gl.deleteShader(vs);
    gl.deleteShader(fs);

    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error("TransitionEngine program link error:", gl.getProgramInfoLog(program));
      gl.deleteProgram(program);
      return null;
    }

    webglTracker.trackCreate("programs", "transition");
    return program;
  }

  // ─── GET OR COMPILE TRANSITION PROGRAM (lazy) ─────────────

  private getProgram(kind: string): CompiledProgram | null {
    if (!this.gl) return null;

    const cached = this.programCache.get(kind);
    if (cached) return cached;

    const def = getTransitionShader(kind);
    if (!def) {
      console.warn(`TransitionEngine: No shader registered for kind "${kind}"`);
      return null;
    }

    const program = this.createProgram(this.gl, TRANSITION_VERTEX_SHADER, def.fragment);
    if (!program) return null;

    const gl = this.gl;
    const vao = gl.createVertexArray()!;
    webglTracker.trackCreate("vaos", "transition");
    gl.bindVertexArray(vao);

    const posLoc = gl.getAttribLocation(program, "a_position");
    const texLoc = gl.getAttribLocation(program, "a_texCoord");

    gl.bindBuffer(gl.ARRAY_BUFFER, this.posBuffer);
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);

    gl.bindBuffer(gl.ARRAY_BUFFER, this.texBuffer);
    gl.enableVertexAttribArray(texLoc);
    gl.vertexAttribPointer(texLoc, 2, gl.FLOAT, false, 0, 0);

    gl.bindVertexArray(null);

    // Cache uniform locations
    const uniforms: CachedUniforms = {
      u_textureA: gl.getUniformLocation(program, "u_textureA"),
      u_textureB: gl.getUniformLocation(program, "u_textureB"),
      u_progress: gl.getUniformLocation(program, "u_progress"),
      u_resolution: gl.getUniformLocation(program, "u_resolution"),
      defaults: new Map(),
      controls: new Map(),
    };
    for (const key of Object.keys(def.defaultUniforms)) {
      uniforms.defaults.set(key, gl.getUniformLocation(program, key));
    }

    const compiled: CompiledProgram = { program, vao, def, uniforms };
    this.programCache.set(kind, compiled);

    // Evict oldest if over limit
    if (this.programCache.size > this.maxCacheSize) {
      const firstKey = Array.from(this.programCache.keys())[0];
      if (firstKey) {
        const old = this.programCache.get(firstKey);
        if (old) {
          gl.deleteProgram(old.program);
          gl.deleteVertexArray(old.vao);
        }
        this.programCache.delete(firstKey);
      }
    }

    return compiled;
  }

  // ─── UPLOAD SOURCE TEXTURE (reuse pre-allocated textures) ──

  private uploadSourceTexture(
    texture: WebGLTexture,
    source: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement,
  ): void {
    const gl = this.gl!;
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    if (!this.sourceTextureInitialized) {
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    }
  }

  // ─── UNIFORM RESOLUTION ──────────────────────────────────────────────

  /**
   * The uniform location a CONTROL key is written to.
   *
   * The control key is mapped to the shader's uniform name through the
   * canonical mapping (`transitions/uniform-names.ts`) and the location is
   * cached (including a `null` result, so a control the shader does not
   * declare is only looked up once).
   */
  private uniformLocation(
    program: WebGLProgram,
    uniforms: CachedUniforms,
    controlKey: string,
  ): WebGLUniformLocation | null {
    const cached = uniforms.controls.get(controlKey);
    if (cached !== undefined) return cached;
    const loc = this.gl
      ? this.gl.getUniformLocation(program, transitionUniformName(controlKey))
      : null;
    uniforms.controls.set(controlKey, loc);
    return loc;
  }

  // ─── CREATE TEXTURE FROM SOURCE (legacy, returns reusable texture) ──

  /**
   * Upload a source element into one of two reusable texture slots.
   * @param slot Which slot: "A" or "B"
   */
  uploadToSlot(
    slot: "A" | "B",
    source: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement,
  ): WebGLTexture | null {
    const texture = slot === "A" ? this.sourceTextureA : this.sourceTextureB;
    if (!texture || !this.gl) return null;
    this.uploadSourceTexture(texture, source);
    return texture;
  }

  /**
   * Create an RG32F data texture in this engine's GL context from interleaved
   * [dx0, dy0, dx1, dy1, ...] normalized UV displacement vectors.
   * Used by morph cut (u_displacement); must live in this context so execute()
   * can bind it to TEXTURE2.
   */
  createDisplacementTexture(
    gridWidth: number,
    gridHeight: number,
    vectors: Float32Array,
  ): WebGLTexture | null {
    if (!this.gl) return null;
    const gl = this.gl;
    const tex = gl.createTexture();
    if (!tex) return null;
    const pixels = new Float32Array(gridWidth * gridHeight * 2);
    for (let i = 0; i < gridWidth * gridHeight; i++) {
      pixels[i * 2] = vectors[i * 2];
      pixels[i * 2 + 1] = vectors[i * 2 + 1];
    }
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(
      gl.TEXTURE_2D, 0, gl.RG32F,
      gridWidth, gridHeight, 0,
      gl.RG, gl.FLOAT, pixels,
    );
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    return tex;
  }

  // ─── EXECUTE TRANSITION ───────────────────────────────────

  /**
   * Render a transition between two textures.
   * Uses a reusable render target to avoid per-frame allocation.
   * @param extraTexture Optional texture bound to TEXTURE2 (used by morph cut for displacement map)
   */
  execute(
    kind: string,
    texA: WebGLTexture,
    texB: WebGLTexture,
    progress: number,
    size: RenderSize,
    easing: string = "linear",
    controls: Record<string, number> = {},
    extraTexture?: WebGLTexture | null,
  ): WebGLTexture | null {
    if (!this.gl || !this.framebuffer) return null;

    const gl = this.gl;

    // Create trace for this execution
    const trace = new TransitionTrace({
      transitionId: `${kind}_${Math.round(performance.now())}`,
      kind,
    });

    trace.start("Shader Compilation");
    const compiled = this.getProgram(kind);
    if (!compiled) {
      trace.end("failed", `No shader registered for kind "${kind}"`);
      trace.printLifecycle();
      return null;
    }
    trace.end("success");

    const { program, vao, def, uniforms } = compiled;

    // Reuse or create render target
    trace.start("Render Target Setup");
    if (!this.renderTarget || this.renderTargetSize.width !== size.width || this.renderTargetSize.height !== size.height) {
      if (this.renderTarget) gl.deleteTexture(this.renderTarget);
      this.renderTarget = gl.createTexture();
      if (!this.renderTarget) {
        trace.end("failed", "Failed to create render target texture");
        trace.printLifecycle();
        return null;
      }
      gl.bindTexture(gl.TEXTURE_2D, this.renderTarget);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, size.width, size.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      this.renderTargetSize = { width: size.width, height: size.height };
    }
    trace.end("success");

    // Bind FBO → render target
    trace.start("Framebuffer Bind");
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.renderTarget, 0);
    gl.viewport(0, 0, size.width, size.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    trace.end("success");

    trace.start("Shader Setup");
    gl.useProgram(program);

    // Bind textures
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texA);
    gl.uniform1i(uniforms.u_textureA, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, texB);
    gl.uniform1i(uniforms.u_textureB, 1);

    // Bind optional extra texture to slot 2 (e.g., displacement map for morph cut)
    if (extraTexture) {
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, extraTexture);
      const dispLoc = gl.getUniformLocation(program, "u_displacement");
      if (dispLoc) gl.uniform1i(dispLoc, 2);
    }

    // Set built-in uniforms
    gl.uniform1f(uniforms.u_progress, applyEasing(progress, easing));
    gl.uniform2f(uniforms.u_resolution, size.width, size.height);

    // Apply default uniforms from shader definition (cached locations)
    for (const [key, value] of Object.entries(def.defaultUniforms)) {
      const loc = uniforms.defaults.get(key);
      if (loc !== undefined) {
        gl.uniform1f(loc, value);
      }
    }

    // Apply runtime control overrides.
    //
    // The uniform name is resolved through the canonical mapping
    // (`transitions/uniform-names.ts`): the GLSL declares `u_softness`,
    // `u_direction`, `u_dipColor_r`…, while the control keys are
    // `softness`, `direction`, `dipColorR`…. The retired code looked the
    // RAW control key up, got `null` for every one of them, and SKIPPED the
    // write — so a transition's softness and direction never reached the GPU
    // and the preview always drew the shader's default.
    for (const [key, value] of Object.entries(controls)) {
      const loc = this.uniformLocation(program, uniforms, key);
      if (loc !== null) {
        gl.uniform1f(loc, value);
      }
    }
    trace.end("success");

    // Draw fullscreen quad
    trace.start("Draw Call");
    gl.bindVertexArray(vao);
    gl.drawArrays(gl.TRIANGLES, 0, 6);
    gl.bindVertexArray(null);
    trace.end("success");

    trace.start("Blit to Canvas");
    // Blit is handled by the caller (blitToCanvas method)
    trace.end("success");

    trace.printLifecycle();

    return this.renderTarget;
  }

  // ─── BLIT TO CANVAS (display render target on screen) ─────

  blitToCanvas(texture: WebGLTexture, size: RenderSize): void {
    if (!this.gl) return;
    const gl = this.gl;

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, size.width, size.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    if (!this.blitProgram) {
      const vs = `#version 300 es
        in vec2 a_position;
        in vec2 a_texCoord;
        out vec2 v_uv;
        void main() {
          gl_Position = vec4(a_position, 0.0, 1.0);
          v_uv = a_texCoord;
        }`;
      const fs = `#version 300 es
        precision highp float;
        in vec2 v_uv;
        uniform sampler2D u_texture;
        out vec4 fragColor;
        void main() {
          fragColor = texture(u_texture, v_uv);
        }`;
      const program = this.createProgram(gl, vs, fs);
      if (program) {
        this.blitProgram = program;
        this.blitUniformTexture = gl.getUniformLocation(program, "u_texture");
        const vao = gl.createVertexArray()!;
        gl.bindVertexArray(vao);
        const posLoc = gl.getAttribLocation(program, "a_position");
        const texLoc = gl.getAttribLocation(program, "a_texCoord");
        gl.bindBuffer(gl.ARRAY_BUFFER, this.posBuffer);
        gl.enableVertexAttribArray(posLoc);
        gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);
        gl.bindBuffer(gl.ARRAY_BUFFER, this.texBuffer);
        gl.enableVertexAttribArray(texLoc);
        gl.vertexAttribPointer(texLoc, 2, gl.FLOAT, false, 0, 0);
        gl.bindVertexArray(null);
        this.blitVAO = vao;
      }
    }

    if (!this.blitProgram || !this.blitVAO) return;

    gl.useProgram(this.blitProgram);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.uniform1i(this.blitUniformTexture, 0);

    gl.bindVertexArray(this.blitVAO);
    gl.drawArrays(gl.TRIANGLES, 0, 6);
    gl.bindVertexArray(null);
  }

  // ─── READ PIXELS (for export / scopes) ────────────────────

  readPixels(texture: WebGLTexture, size: RenderSize): ImageData | null {
    if (!this.gl || !this.framebuffer) return null;

    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);

    const pixels = new Uint8Array(size.width * size.height * 4);
    gl.readPixels(0, 0, size.width, size.height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    return new ImageData(new Uint8ClampedArray(pixels), size.width, size.height);
  }

  // ─── BLIT TO TARGET CANVAS (readPixels + putImageData) ───

  blitToTargetCanvas(texture: WebGLTexture, size: RenderSize, targetCanvas: HTMLCanvasElement): boolean {
    const imageData = this.readPixels(texture, size);
    if (!imageData) return false;

    const flipped = new Uint8ClampedArray(imageData.data.length);
    const rowSize = size.width * 4;
    for (let y = 0; y < size.height; y++) {
      const srcRow = (size.height - 1 - y) * rowSize;
      const dstRow = y * rowSize;
      flipped.set(new Uint8ClampedArray(imageData.data.buffer, srcRow, rowSize), dstRow);
    }

    targetCanvas.width = size.width;
    targetCanvas.height = size.height;
    const ctx = targetCanvas.getContext("2d");
    if (!ctx) return false;
    ctx.putImageData(new ImageData(flipped, size.width, size.height), 0, 0);
    return true;
  }

  // ─── GET GL CONTEXT ───────────────────────────────────────

  getGL(): WebGL2RenderingContext | null {
    return this.gl;
  }

  // ─── CHECK IF A TRANSITION KIND IS REGISTERED ─────────────

  hasTransition(kind: string): boolean {
    return getTransitionShader(kind) !== undefined;
  }

  // ─── CLEANUP ──────────────────────────────────────────────

  destroy(): void {
    if (!this.gl) return;
    const gl = this.gl;

    for (const cached of Array.from(this.programCache.values())) {
      gl.deleteProgram(cached.program);
      gl.deleteVertexArray(cached.vao);
    }
    this.programCache.clear();

    if (this.framebuffer) { gl.deleteFramebuffer(this.framebuffer); this.framebuffer = null; }
    if (this.posBuffer) { gl.deleteBuffer(this.posBuffer); this.posBuffer = null; }
    if (this.texBuffer) { gl.deleteBuffer(this.texBuffer); this.texBuffer = null; }
    if (this.blitProgram) { gl.deleteProgram(this.blitProgram); this.blitProgram = null; }
    if (this.blitVAO) { gl.deleteVertexArray(this.blitVAO); this.blitVAO = null; }
    if (this.sourceTextureA) { gl.deleteTexture(this.sourceTextureA); this.sourceTextureA = null; }
    if (this.sourceTextureB) { gl.deleteTexture(this.sourceTextureB); this.sourceTextureB = null; }
    if (this.renderTarget) { gl.deleteTexture(this.renderTarget); this.renderTarget = null; }

    this.gl = null;
    this.canvas = null;
  }
}

// ─── FACTORY ─────────────────────────────────────────────────

export function createTransitionEngine(config?: TransitionEngineConfig): TransitionEngine {
  return new TransitionEngine(config);
}
