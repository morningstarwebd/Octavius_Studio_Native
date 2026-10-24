export type EffectCategory =
  | "adjust"
  | "blur-sharpen"
  | "channel"
  | "color-correction"
  | "distort"
  | "film-impact-essential"
  | "film-impact-lights"
  | "film-impact-motion"
  | "film-impact-tools"
  | "generate"
  | "image-control"
  | "immersive-video"
  | "keying"
  | "lights"
  | "noise-grain"
  | "perspective"
  | "stylize"
  | "time"
  | "transform"
  | "transition-effect"
  | "utility"

export type EffectControlType = "range" | "color" | "select" | "toggle" | "text";

export interface EffectControl {
  key: string;
  label: string;
  type: EffectControlType;
  default: number | string | boolean;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  options?: { label: string; value: string }[];
  animatable?: boolean;
  description?: string;
}

export interface AppliedEffect {
  id: string;
  kind: string;
  params: Record<string, number | string | boolean>;
  /**
   * Optional here (legacy/loose producer contract); the canonical engine
   * definition in engine/engine-core.ts requires it. All consumers treat
   * `undefined` as enabled (`enabled !== false`).
   */
  enabled?: boolean;
}

export type EffectExecutionMode = "css" | "webgl" | "webgpu" | "canvas2d";

export interface EffectExecutionProfile {
  preferred: EffectExecutionMode;
  fallback: EffectExecutionMode[];
  supportsKeyframes: boolean;
  complexity: "low" | "medium" | "high";
  estimatedMemory: number;
}

export interface VideoEffectDef {
  id: string;
  kind: string;
  name: string;
  category: EffectCategory;
  description: string;
  controls: EffectControl[];
  buildFilter: (params: Record<string, any>) => {
    filter?: string;
    style?: Record<string, string | number>;
  };
  executionProfile?: EffectExecutionProfile;
}

// ─── Helper ───────────────────────────────────────────────────────────────────

/**
 * A CSS number: at most two decimals, with the trailing zeros dropped.
 *
 * `blur(0.00px)` is not the same string as `blur(0px)`, and the panel's
 * "an effect at zero strength must render nothing" check looks at the
 * literal arguments - so a zero must stay a bare `0`.
 */
