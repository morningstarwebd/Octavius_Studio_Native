/**
 * render/shared/render-context.ts — RenderContext + diagnostics
 *
 * Single dependency object passed to every renderer.
 * Renderer never imports services directly.
 */

// ─── Diagnostics ──────────────────────────────────────────────────────────

export interface RenderLogger {
  info(msg: string, data?: unknown): void;
  warn(msg: string, data?: unknown): void;
  error(msg: string, data?: unknown): void;
}

export interface RenderProfiler {
  start(label: string): void;
  end(label: string): number;
  summary(): Map<string, { count: number; totalMs: number; avgMs: number }>;
}

export interface RenderMetrics {
  frameCount: number;
  totalRenderMs: number;
  totalEncodeMs: number;
  totalEvaluateMs: number;
  cacheHits: number;
  cacheMisses: number;
}

export interface DebugFlags {
  showBounds: boolean;
  showZIndex: boolean;
  showTransitions: boolean;
  showEffectChain: boolean;
  traceFrame: number | null;
}

export interface CompileTraceEntry {
  readonly nodeId: string;
  readonly hash: string;
  readonly reused: boolean;
  readonly compileMs: number;
}

export interface EvaluationTraceEntry {
  readonly nodeId: string;
  readonly timeMs: number;
  readonly interpolated: boolean;
  readonly evaluateMs: number;
}

export interface RenderTraceEntry {
  readonly nodeId: string;
  readonly frame: number;
  readonly renderMs: number;
}

export interface EncoderTraceEntry {
  readonly frame: number;
  readonly encodeMs: number;
  readonly format: string;
}

export interface RenderTracer {
  compileTrace: CompileTraceEntry[];
  evaluationTrace: EvaluationTraceEntry[];
  renderTrace: RenderTraceEntry[];
  encoderTrace: EncoderTraceEntry[];
}

// ─── Registries ───────────────────────────────────────────────────────────

export interface EffectRegistry {
  get(kind: string): unknown | null;
  register(kind: string, effect: unknown): void;
}

export interface CompositorRegistry {
  get(kind: string): unknown | null;
  register(kind: string, compositor: unknown): void;
}

// ─── Font Provider ────────────────────────────────────────────────────────

export interface FontProvider {
  getFont(family: string, url?: string): Promise<FontFace | null>;
}

// ─── RenderContext ────────────────────────────────────────────────────────

export interface RenderContext {
  readonly frame: number;
  readonly fps: number;
  readonly timeMs: number;
  readonly durationMs: number;

  readonly canvas: HTMLCanvasElement;
  readonly ctx: CanvasRenderingContext2D;
  readonly width: number;
  readonly height: number;

  readonly assetProvider: AssetProvider;
  readonly fontProvider: FontProvider;

  readonly effectRegistry: EffectRegistry;
  readonly compositorRegistry: CompositorRegistry;

  readonly logger: RenderLogger;
  readonly profiler: RenderProfiler;
  readonly metrics: RenderMetrics;
  readonly debugFlags: DebugFlags;
  readonly tracer: RenderTracer;

  readonly signal: AbortSignal;
  readonly quality: "draft" | "normal" | "high";
}

// ─── AssetProvider (forward reference) ────────────────────────────────────

export interface AssetProvider {
  getVideoDecoder(src: string): Promise<VideoDecoderHandle | null>;
  getImageBitmap(src: string): Promise<ImageBitmap | null>;
  getFont(family: string, url?: string): Promise<FontFace | null>;
  getAudioBuffer(src: string): Promise<AudioBuffer | null>;
  preload(requests: readonly AssetRequest[]): Promise<void>;
  dispose(): void;
}

export interface VideoDecoderHandle {
  readonly src: string;
  readonly durationMs: number;
  seek(timeMs: number): Promise<CanvasImageSource | null>;
  dispose(): void;
}

export interface AssetRequest {
  readonly type: "video" | "image" | "font" | "audio";
  readonly src: string;
  readonly url?: string;
}
