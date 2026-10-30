/**
 * render/shared/preview-evaluation-types.ts — result shapes of the canonical evaluator.
 *
 * Split from `preview-evaluation.ts` (plan §437) so the evaluator stays a small
 * orchestration module; the public entry re-exports every type here.
 */

export interface EvaluatedTransform {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly scaleX: number;
  readonly scaleY: number;
  readonly rotate: number;
  readonly flipX: boolean;
  readonly flipY: boolean;
  readonly anchorX: number;
  readonly anchorY: number;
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
  readonly boxShadow?: string;
  readonly backdropFilter?: string;
  readonly WebkitBackdropFilter?: string;
}

export interface EvaluatedEffects {
  readonly filter: string;
  readonly style: Record<string, string | number>;
}

export interface PreviewEvaluation {
  readonly transform: EvaluatedTransform;
  readonly typography: EvaluatedTypography | null;
  readonly effects: EvaluatedEffects;
  readonly opacity: number;
  readonly filter: string;
  readonly clipPath: string;
}
