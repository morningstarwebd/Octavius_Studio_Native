/**
 * render/shared/scene-ir.ts — Scene IR types
 *
 * The stable contract between the editing engine and all downstream systems.
 * Immutable by design — every collection is readonly.
 */

// ─── PropertyTrack (generic) ──────────────────────────────────────────────

export interface PropertyTrack<T> {
  readonly staticValue: T;
  readonly keyframes: readonly Keyframe<T>[] | null;
}

export interface Keyframe<T> {
  readonly time: number;
  readonly value: T;
  readonly interpolation: "linear" | "ease" | "ease-in" | "ease-out" | "ease-in-out" | "step" | "bezier";
}

// ─── NodeRenderer (plugin pointer) ────────────────────────────────────────

export interface NodeRenderer {
  render(
    ctx: CanvasRenderingContext2D,
    node: VideoNode | CaptionNode,
    frame: EvaluatedFrame,
    context: unknown,
  ): void;
}

// ─── VideoNode ────────────────────────────────────────────────────────────

export interface VideoNode {
  readonly kind: "video";
  readonly id: string;
  readonly revision: number;
  readonly hash: string;
  readonly dependencies: readonly string[];
  readonly zIndex: number;
  readonly trackOrder: number;

  readonly src: string;
  readonly displayFrom: number;
  readonly displayTo: number;
  readonly trimFrom: number;
  readonly trimTo: number;
  readonly staticTransform: {
    readonly anchorX: number;
    readonly anchorY: number;
    readonly width: number;
    readonly height: number;
  };
  readonly crop: { readonly top: number; readonly right: number; readonly bottom: number; readonly left: number } | null;

  readonly effectIds: readonly string[];

  readonly tracks: {
    readonly x: PropertyTrack<number>;
    readonly y: PropertyTrack<number>;
    readonly scaleX: PropertyTrack<number>;
    readonly scaleY: PropertyTrack<number>;
    readonly rotate: PropertyTrack<number>;
    readonly opacity: PropertyTrack<number>;
    readonly [effectParam: string]: PropertyTrack<number>;
  };

  readonly renderer: NodeRenderer;
}

// ─── AudioNode ────────────────────────────────────────────────────────────

export interface AudioNode {
  readonly kind: "audio";
  readonly id: string;
  readonly revision: number;
  readonly hash: string;
  readonly dependencies: readonly string[];
  readonly src: string;
  readonly trimFromMs: number;
  readonly trimToMs: number;
  readonly startMs: number;
  readonly fadeInMs: number;
  readonly fadeOutMs: number;
  readonly tracks: {
    readonly volume: PropertyTrack<number>;
    readonly playbackRate: PropertyTrack<number>;
  };
}

// ─── CaptionNode ──────────────────────────────────────────────────────────

export interface SemanticWord {
  readonly index: number;
  readonly text: string;
  readonly startMs: number;
  readonly endMs: number;
  readonly isActive: boolean;
  readonly isAppeared: boolean;
  readonly isKeyword: boolean;
  readonly isPower: boolean;
  readonly lineIndex: number;
  readonly positionInLine: number;
  readonly lineWordCount: number;
}

export interface LineBreak {
  readonly afterWordIndex: number;
  readonly lineIndex: number;
}

export interface EvaluatedTypography {
  readonly fontFamily: string;
  readonly fontWeight: string | number;
  readonly fontStyle: string;
  readonly fontSize: number | string;
  readonly lineHeight: string | number;
  readonly letterSpacing: string | number;
  readonly wordSpacing: string | number;
  readonly textAlign: string;
  readonly color: string;
  readonly textShadow: string;
  readonly WebkitTextStroke: string;
  readonly paintOrder: string;
  readonly textTransform: string;
  readonly wordWrap: string;
  readonly wordBreak: string;
  readonly direction: string;
  readonly writingMode: string;
  readonly maxWidth: number | string;
  readonly textDecoration: string;
  readonly backgroundImage?: string;
  readonly backgroundClip?: string;
  readonly WebkitBackgroundClip?: string;
  readonly WebkitTextFillColor?: string;
  readonly padding?: string;
  readonly backgroundColor?: string;
  readonly borderRadius?: string;
  readonly border?: string;
  readonly backdropFilter?: string;
  readonly WebkitBackdropFilter?: string;
}

export interface CaptionNode {
  readonly kind: "caption";
  readonly id: string;
  readonly revision: number;
  readonly hash: string;
  readonly dependencies: readonly string[];
  readonly displayFrom: number;
  readonly displayTo: number;
  readonly zIndex: number;
  readonly trackOrder: number;

  readonly layoutMode: "straight" | "doubleLine" | "stackedLines" | "break";
  readonly words: readonly SemanticWord[];
  readonly lineBreaks: readonly LineBreak[];
  readonly wordBehavior: string;
  readonly perWordStaggerMs: number;
  readonly animationDuration: number;
  readonly typography: EvaluatedTypography;
  readonly staticTransform: {
    readonly anchorX: number;
    readonly anchorY: number;
    readonly width: number;
    readonly height: number;
  };
  readonly tracks: {
    readonly x: PropertyTrack<number>;
    readonly y: PropertyTrack<number>;
    readonly scaleX: PropertyTrack<number>;
    readonly scaleY: PropertyTrack<number>;
    readonly rotate: PropertyTrack<number>;
    readonly flipX: PropertyTrack<number>;
    readonly flipY: PropertyTrack<number>;
    readonly opacity: PropertyTrack<number>;
  };
  readonly renderer: NodeRenderer;
}

// ─── TransitionNode ───────────────────────────────────────────────────────

export interface TransitionNode {
  readonly kind: "transition";
  readonly id: string;
  readonly revision: number;
  readonly hash: string;
  readonly outgoingClipId: string;
  readonly incomingClipId: string | null;
  readonly durationMs: number;
  readonly timeRange: { readonly start: number; readonly end: number };
  readonly easing: string;
  readonly params: Record<string, number>;
}

// ─── EffectNode (first-class IR node) ─────────────────────────────────────

/**
 * JSON-safe effect parameter value. Structured parameters (e.g. a mask
 * effect's `effectMasks`) must survive transport losslessly; only
 * non-serializable values (functions/symbols) are rejected at the boundary.
 */
export type EffectParamValue =
  | number
  | string
  | boolean
  | null
  | readonly EffectParamValue[]
  | { readonly [key: string]: EffectParamValue };

export interface EffectNode {
  readonly kind: "effect";
  readonly id: string;
  readonly revision: number;
  readonly hash: string;
  readonly parentClipId: string;
  readonly effectKind: string;
  readonly order: number;
  readonly params: Readonly<Record<string, EffectParamValue>>;
  readonly execution: "css" | "webgl" | "canvas2d";
}

// ─── SceneNode (union) ────────────────────────────────────────────────────

export type SceneNode =
  | VideoNode
  | AudioNode
  | CaptionNode
  | TransitionNode
  | EffectNode;

// ─── EvaluatedFrame (per-frame dynamic state) ─────────────────────────────

export interface NodeFrameState {
  readonly nodeId: string;
  readonly x: number;
  readonly y: number;
  readonly scaleX: number;
  readonly scaleY: number;
  readonly rotate: number;
  readonly flipX: number;
  readonly flipY: number;
  readonly opacity: number;
  readonly transitionOpacity: number;
  readonly transitionProgress: number;
  readonly effectParams: Map<string, number>;
}

export interface EvaluatedFrame {
  readonly timeMs: number;
  readonly frame: number;
  readonly nodeStates: Map<string, NodeFrameState>;
}

// ─── SceneIR (stable contract) ────────────────────────────────────────────

export interface SceneIR {
  readonly version: number;
  readonly schemaVersion: number;
  readonly engineVersion: number;
  readonly width: number;
  readonly height: number;
  readonly fps: number;
  readonly durationMs: number;
  readonly background: { readonly type: string; readonly value: string };
  readonly nodes: readonly SceneNode[];
  readonly nodeIndex: ReadonlyMap<string, SceneNode>;
  readonly effectIndex: ReadonlyMap<string, readonly EffectNode[]>;
}
