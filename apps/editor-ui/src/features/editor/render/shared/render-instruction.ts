/**
 * render/shared/render-instruction.ts — Precomputed render instructions
 *
 * The evaluator produces EvaluatedScene.
 * buildRenderInstructions() maps it to RenderInstruction[].
 * The renderer executes instructions without evaluating anything.
 *
 * This is the contract between evaluation and rendering.
 */

import type { ResolvedVisualStyle, EvaluatedCrop } from "./evaluated-scene";

// ─── Base Instruction ─────────────────────────────────────────────────────

interface BaseInstruction {
  readonly kind: string;
  readonly renderOrder: number;
  readonly nodeId: string;
  readonly opacity: number;
  readonly transitionOpacity: number;
  readonly filter: string;
  readonly image: CanvasImageSource | null;
  readonly transform: {
    readonly x: number;
    readonly y: number;
    readonly scaleX: number;
    readonly scaleY: number;
    readonly rotate: number;
    readonly anchorX: number;
    readonly anchorY: number;
    readonly width: number;
    readonly height: number;
  };
  readonly crop: {
    readonly top: number;
    readonly right: number;
    readonly bottom: number;
    readonly left: number;
  } | null;
}

// ─── Video Instruction ────────────────────────────────────────────────────

export interface DrawVideoInstruction extends BaseInstruction {
  readonly kind: "drawVideo";
  readonly src: string;
  readonly localTimeMs: number;
}

// ─── Image Instruction ────────────────────────────────────────────────────

export interface DrawImageInstruction extends BaseInstruction {
  readonly kind: "drawImage";
  readonly src: string;
}

// ─── Text Instruction ─────────────────────────────────────────────────────

export interface DrawTextInstruction extends BaseInstruction {
  readonly kind: "drawText";
  readonly text: string;
  readonly typography: {
    readonly fontFamily: string;
    readonly fontWeight: string | number;
    readonly fontStyle: string;
    readonly fontSize: number;
    readonly color: string;
    readonly textAlign: string;
    readonly textShadow: string;
    readonly WebkitTextStroke: string;
    readonly paintOrder: string;
    readonly backgroundImage: string | null;
    readonly backgroundClip: string | null;
    readonly WebkitBackgroundClip: string | null;
    readonly WebkitTextFillColor: string | null;
    readonly padding: string | null;
    readonly backgroundColor: string | null;
    readonly borderRadius: string | null;
    readonly border: string | null;
  };
  readonly words: readonly {
    readonly text: string;
    readonly x: number;
    readonly y: number;
    readonly width: number;
    readonly height: number;
    readonly isActive: boolean;
    readonly color: string;
    readonly opacity: number;
    readonly fontSize: number;
    readonly fontWeight: string | number;
    readonly fontStyle: string;
    readonly fontFamily: string;
    readonly textShadow: string;
    readonly stroke: string;
    readonly gradient: string | null;
    readonly scale: number;
    readonly translateX: number;
    readonly translateY: number;
    readonly blur: number;
    readonly underline: boolean;
    readonly strikethrough: boolean;
    readonly backgroundColor: string | null;
    readonly backgroundOpacity: number;
    readonly borderRadius: number;
    readonly padding: number;
    readonly borderWidth: number;
    readonly borderColor: string | null;
    readonly boxShadow: {
      readonly x: number;
      readonly y: number;
      readonly blur: number;
      readonly color: string;
    } | null;
  }[];
  readonly staticTransform: {
    readonly width: number;
    readonly height: number;
  };
  /** Resolved LayoutResult geometry (box + pivot) — TRANSFORM_CONTRACT.md §3. */
  readonly layout: {
    readonly pivotX: number;
    readonly pivotY: number;
    readonly boxWidth: number;
    readonly boxHeight: number;
  } | null;
}

// ─── Union Type ───────────────────────────────────────────────────────────

export type RenderInstruction = DrawVideoInstruction | DrawImageInstruction | DrawTextInstruction;
