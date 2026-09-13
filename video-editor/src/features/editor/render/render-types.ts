/**
 * render-types.ts
 * ─────────────────────────────────────────────────────────────
 * Render Intermediate Representation (IR)
 * Defines the data structures for the render pipeline:
 * passes, nodes, graphs, and backend abstraction.
 */

export type RenderBackend = "css" | "canvas2d" | "webgl" | "webgpu" | "worker";

export interface RenderSize {
  width: number;
  height: number;
  frameRate: number;
}

export interface RenderRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface RenderTransform {
  positionX: number;
  positionY: number;
  scaleX: number;
  scaleY: number;
  rotation: number;
  anchorX: number;
  anchorY: number;
}

export interface RenderOpacity {
  opacity: number;
  blendMode: BlendMode;
}

export type BlendMode =
  | "normal"
  | "multiply"
  | "screen"
  | "overlay"
  | "darken"
  | "lighten"
  | "color-dodge"
  | "color-burn"
  | "hard-light"
  | "soft-light"
  | "difference"
  | "exclusion";

export type EffectExecutionMode = "css" | "webgl" | "webgpu" | "canvas2d";

export interface EffectExecutionProfile {
  /** Preferred execution backend */
  preferred: EffectExecutionMode;
  /** Fallback backends in order of preference */
  fallback: EffectExecutionMode[];
  /** Whether this effect supports keyframe animation */
  supportsKeyframes: boolean;
  /** Estimated complexity (affects scheduling) */
  complexity: "low" | "medium" | "high";
  /** GPU memory estimate in bytes (approximate) */
  estimatedMemory: number;
}

export interface EffectPassParams {
  [key: string]: number | string | boolean | number[];
}

export interface EffectPass {
  id: string;
  effectKind: string;
  name: string;
  enabled: boolean;
  params: EffectPassParams;
  keyframes?: KeyframeTrack;
  execution: EffectExecutionProfile;
}

export interface Keyframe {
  time: number;
  value: number;
  easing: "linear" | "ease-in" | "ease-out" | "ease-in-out" | "bezier";
  bezierControlIn?: [number, number];
  bezierControlOut?: [number, number];
}

export interface KeyframeTrack {
  property: string;
  keyframes: Keyframe[];
}

export interface TransitionPass {
  id: string;
  transitionKind: string;
  name: string;
  duration: number;
  easing: "linear" | "ease-in" | "ease-out" | "ease-in-out" | "ease-in-out-cubic";
  direction: TransitionDirection;
  progress: number;
  params?: Record<string, number>;
}

export type TransitionDirection =
  | "forward"
  | "reverse"
  | "left-to-right"
  | "right-to-left"
  | "top-to-bottom"
  | "bottom-to-top"
  | "center-out"
  | "center-in";

export interface MediaSource {
  type: "video" | "image" | "audio" | "text" | "adjustment-layer" | "color-matte";
  src?: string;
  text?: string;
  color?: string;
  duration: number;
  intrinsicWidth?: number;
  intrinsicHeight?: number;
}

export interface RenderNode {
  id: string;
  type: "media" | "effect" | "transition" | "composite" | "output";
  media?: MediaSource;
  effects: EffectPass[];
  transition?: TransitionPass;
  transform: RenderTransform;
  opacity: RenderOpacity;
  crop?: CropRect;
  mask?: MaskData;
  trim: TrimRange;
  trackId: string;
}

export interface CropRect {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export interface MaskData {
  type: "none" | "alpha" | "luma" | "vector";
  inverted: boolean;
  feather: number;
  expansion: number;
  path?: MaskPathPoint[];
}

export interface MaskPathPoint {
  x: number;
  y: number;
  controlIn?: [number, number];
  controlOut?: [number, number];
}

export interface TrimRange {
  start: number;
  end: number;
  offset: number;
}

export interface RenderPass {
  id: string;
  nodes: RenderNode[];
  inputs: string[];
  outputs: string[];
  dependencies: string[];
  backend: RenderBackend;
  size: RenderSize;
}

export interface CompositeGraph {
  id: string;
  name: string;
  passes: RenderPass[];
  nodes: Map<string, RenderNode>;
  duration: number;
  size: RenderSize;
  currentTime: number;
  previewBackend: RenderBackend;
  exportBackend: RenderBackend;
}

export interface LumetriParams {
  basicCorrection: {
    enabled: boolean;
    whiteBalance: {
      temperature: number;
      tint: number;
    };
    light: {
      exposure: number;
      contrast: number;
      highlights: number;
      shadows: number;
      whites: number;
      blacks: number;
    };
    saturation: number;
    inputLut: string;
  };
  colorWheelsAndMatch: {
    enabled: boolean;
    shadows: { r: number; g: number; b: number };
    midtones: { r: number; g: number; b: number };
    highlights: { r: number; g: number; b: number };
    shadowsAmount: number;
    midtonesAmount: number;
    highlightsAmount: number;
  };
  curves: {
    enabled: boolean;
    rgbCurves: {
      enabled: boolean;
      master: { enabled: boolean; points: { x: number; y: number }[] };
      red: { enabled: boolean; points: { x: number; y: number }[] };
      green: { enabled: boolean; points: { x: number; y: number }[] };
      blue: { enabled: boolean; points: { x: number; y: number }[] };
    };
    hueSatCurves: {
      enabled: boolean;
      hueVsSat: { enabled: boolean; points: { x: number; y: number }[] };
      hueVsHue: { enabled: boolean; points: { x: number; y: number }[] };
      hueVsLuma: { enabled: boolean; points: { x: number; y: number }[] };
      lumaVsSat: { enabled: boolean; points: { x: number; y: number }[] };
      satVsSat: { enabled: boolean; points: { x: number; y: number }[] };
    };
  };
  hslSecondary: {
    enabled: boolean;
    key: number;
    selector: number;
    refine: number;
    correction: number;
  };
  vignette: {
    enabled: boolean;
    amount: number;
    midpoint: number;
    roundness: number;
    feather: number;
  };
  mask: {
    enabled: boolean;
    feather: number;
    opacity: number;
    expansion: number;
    inverted: boolean;
  };
  creative: {
    enabled: boolean;
    look: string;
    intensity: number;
    adjustments: {
      fadedFilm: number;
      sharpen: number;
      vibrance: number;
      saturation: number;
    };
    shadowTint: { r: number; g: number; b: number };
    highlightTint: { r: number; g: number; b: number };
    tintBalance: number;
  };
}

export interface RenderFrameResult {
  frame: ImageData | HTMLCanvasElement | WebGLTexture | null;
  backend: RenderBackend;
  metadata: {
    renderTime: number;
    passCount: number;
    cached: boolean;
  };
}

export interface RenderRequest {
  graphId: string;
  time: number;
  size: RenderSize;
  backend: RenderBackend;
  outputNode: string;
  signals?: AbortSignal[];
}

export interface BackendCapabilities {
  webgl: boolean;
  webgpu: boolean;
  webgl2: boolean;
  maxTextureSize: number;
  maxVertexTextures: number;
  maxFragmentTextures: number;
  supportsFloatTextures: boolean;
  supportsHalfFloatTextures: boolean;
  shaderPrecision: "highp" | "mediump" | "lowp";
}

export interface EffectPassRegistry {
  [effectKind: string]: EffectExecutionProfile;
}

export interface TransitionPassRegistry {
  [transitionKind: string]: {
    preferred: "css" | "webgl" | "webgpu";
    fallback: ("css" | "webgl" | "webgpu")[];
    supportsKeyframes: boolean;
    complexity: "low" | "medium" | "high";
  };
}