/**
 * Canonical evaluated scene types.
 *
 * These are the output types of the canonical evaluator.
 * Both Preview and Export consume these types.
 */

import type { EvaluatedTransform, EvaluatedTypography } from "./preview-evaluation";
import type { RevisionToken } from "./revision-token";
import type { CanonicalWord } from "./canonical";
import type { ResolvedLayoutResult } from "./caption-word-evaluator";
import type {
	CameraGeometry,
	RecordlyCameraFrame,
	RecordlyCursorFrame,
} from "../../recordly";

// ─── Screen Recording (recordly camera + cursor) ──────────────────────────

/**
 * Canonical per-frame result of the screen-recording overlay: the zoom camera
 * and the replayed cursor, plus the mask geometry needed to place the cursor
 * (normalised recording coords) in stage pixels. `null` on a clip with no
 * `details.recordly`. Mirrors exactly what the live preview paints — see
 * `render/shared/screen-recording-evaluation.ts`.
 */
export interface EvaluatedScreenRecording {
	readonly camera: RecordlyCameraFrame;
	readonly cursor: RecordlyCursorFrame | null;
	readonly geometry: CameraGeometry;
}

// ─── Effect Pipeline (ordered, executable) ────────────────────────────────

export interface EffectStep {
  readonly kind: string;
  readonly order: number;
  readonly params: Record<string, number | string | boolean>;
  readonly execution: "css" | "webgl" | "canvas2d";
  readonly apply: (ctx: CanvasRenderingContext2D, image: CanvasImageSource) => void;
}

export interface EvaluatedEffectPipeline {
  readonly steps: readonly EffectStep[];
}

// ─── Crop ─────────────────────────────────────────────────────────────────

export interface EvaluatedCrop {
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly left: number;
  readonly asClipPath: string;
}

// ─── Caption Layout (semantic, renderer-agnostic) ─────────────────────────

export interface EvaluatedCaptionLayout {
  readonly lines: readonly EvaluatedLine[];
  readonly totalLineCount: number;
  readonly layoutMode: "straight" | "doubleLine" | "stackedLines" | "break";
  readonly wordBehavior: string;
  readonly perWordStaggerMs: number;
  readonly animationDuration: number;
}

export interface EvaluatedLine {
  readonly lineIndex: number;
  readonly words: readonly EvaluatedWord[];
  readonly alignment: "left" | "center" | "right" | "justify";
  readonly alignSource?: "global" | "per-word";
  readonly alignWord?: number;
}

export interface EvaluatedWord {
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
  readonly color: string;
  readonly opacity: number;
  readonly scale: number;
  readonly rotation: number;
  readonly translateX: number;
  readonly translateY: number;
  readonly textShadow: string;
  readonly stroke: string;
  readonly gradient: string | null;
  readonly fontFamily: string;
  readonly fontWeight: string | number;
  readonly fontStyle: string;
  readonly fontSize: number;
}

// ─── Media ────────────────────────────────────────────────────────────────

export interface EvaluatedMedia {
  readonly src: string | null;
  readonly trimFrom: number;
  readonly trimTo: number;
}

// ─── Audio ────────────────────────────────────────────────────────────────

export interface EvaluatedAudio {
  readonly src: string;
  readonly volume: number;
  readonly playbackRate: number;
  readonly fadeInMs: number;
  readonly fadeOutMs: number;
  readonly trimFromMs: number;
  readonly trimToMs: number;
  readonly startMs: number;
}

// ─── Compositing ──────────────────────────────────────────────────────────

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

export interface EvaluatedCompositing {
  readonly opacity: number;
  readonly blendMode: BlendMode;
}

// ─── Resolved Visual Style (semantic, renderer-agnostic) ──────────────────

export interface ResolvedFilter {
  readonly kind: string;
  readonly value: number;
}

export interface ResolvedShadow {
  readonly x: number;
  readonly y: number;
  readonly blur: number;
  readonly color: string;
}

export interface ResolvedStroke {
  readonly color: string;
  readonly width: number;
}

export interface ResolvedFill {
  readonly color: string;
  readonly backgroundImage: string | null;
  readonly backgroundClip: string | null;
  readonly WebkitBackgroundClip: string | null;
  readonly WebkitTextFillColor: string | null;
  readonly padding: string | null;
  readonly backgroundColor: string | null;
  readonly borderRadius: string | null;
  readonly border: string | null;
}

export interface ResolvedVisualStyle {
  readonly filters: readonly ResolvedFilter[];
  readonly shadows: readonly ResolvedShadow[];
  readonly strokes: readonly ResolvedStroke[];
  readonly fill: ResolvedFill | null;
}

// ─── Clip (composed from domain objects) ──────────────────────────────────

export interface EvaluatedClip {
  readonly clipId: string;
  readonly type: string;
  readonly visible: boolean;
  readonly zIndex: number;
  readonly transform: EvaluatedTransform;
  readonly compositing: EvaluatedCompositing;
  readonly effects: EvaluatedEffectPipeline;
  readonly crop: EvaluatedCrop | null;
  readonly typography: EvaluatedTypography | null;
  readonly captionLayout: EvaluatedCaptionLayout | null;
  readonly captionLayoutResult: ResolvedLayoutResult | null;
  readonly canonicalWords: readonly CanonicalWord[] | null;
  readonly media: EvaluatedMedia | null;
  readonly resolvedRenderStyle: ResolvedVisualStyle;
  readonly transitionOpacity: number;
  readonly recordly: EvaluatedScreenRecording | null;
}

// ─── Audio Graph ──────────────────────────────────────────────────────────

export interface AudioNode {
  readonly id: string;
  readonly src: string;
  readonly volume: number;
  readonly playbackRate: number;
  readonly fadeInMs: number;
  readonly fadeOutMs: number;
  readonly trimFromMs: number;
  readonly trimToMs: number;
  readonly startMs: number;
}

export interface AudioConnection {
  readonly from: string;
  readonly to: string;
  readonly type: "direct" | "duck";
  readonly duckAmount?: number;
}

export interface EvaluatedAudioGraph {
  readonly nodes: readonly AudioNode[];
  readonly connections: readonly AudioConnection[];
}

// ─── Scene ────────────────────────────────────────────────────────────────

export interface EvaluatedScene {
  readonly version: number;
  readonly revision: RevisionToken;
  readonly timeMs: number;
  readonly fps: number;
  readonly width: number;
  readonly height: number;
  readonly background: { readonly type: string; readonly value: string };
  readonly clips: readonly EvaluatedClip[];
  readonly audioGraph: EvaluatedAudioGraph;
}
