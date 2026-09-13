/**
 * canonical.ts — Canonical Text Evaluation serializer (TypeScript side).
 *
 * The Canonical Specification (specs/canonical-text-schema/*.schema.json) is the
 * single source of truth for the text-evaluation architecture. This module is the
 * TypeScript evaluator's serializer: it emits Canonical JSON that MUST be key-for-key
 * identical to the Rust serializer (native-export-runtime/crates/evaluation/src/canonical.rs).
 *
 * Contract:
 * - Every visual property exists on EVERY emitted word (inheritance/merging already
 *   applied by the evaluator). Renderers never fall back, merge, or compute.
 * - Unknown editor properties fail validation upstream; they are never silently dropped.
 * - schemaMajor = breaking change, schemaMinor = new field, schemaPatch = docs/tests only.
 */

export interface CanonicalColor {
  readonly r: number;
  readonly g: number;
  readonly b: number;
  readonly a: number;
}

export interface CanonicalGradientStop {
  readonly position: number;
  readonly color: CanonicalColor;
}

export interface CanonicalGradient {
  readonly angle: number;
  readonly stops: readonly CanonicalGradientStop[];
}

export interface CanonicalStroke {
  readonly width: number;
  readonly color: CanonicalColor;
}

export interface CanonicalShadow {
  readonly x: number;
  readonly y: number;
  readonly blur: number;
  readonly color: CanonicalColor;
}

export interface CanonicalGlow {
  readonly amount: number;
  readonly radius: number;
  readonly color: CanonicalColor;
}

export interface CanonicalBorder {
  readonly width: number;
  readonly color: CanonicalColor;
}

export interface CanonicalHighlight {
  readonly color: CanonicalColor;
  readonly opacity: number;
  readonly progress: number;
}

export interface CanonicalReveal {
  readonly progress: number;
  readonly direction:
    | "left-to-right"
    | "right-to-left"
    | "top-to-bottom"
    | "bottom-to-top"
    | "karaoke";
}

export interface CanonicalTransform2D {
  readonly x: number;
  readonly y: number;
  readonly scaleX: number;
  readonly scaleY: number;
  readonly rotate: number;
  readonly anchorX: number;
  readonly anchorY: number;
  readonly flipX: boolean;
  readonly flipY: boolean;
}

export type CanonicalAnimationKind =
  | "none"
  | "fade-in"
  | "slide-up"
  | "scale-pop"
  | "bounce"
  | "pulse-glow"
  | "word-reveal"
  | "karaoke"
  | "type-in"
  | "slide-up-impact"
  | "staggered-line-reveal"
  | "slide-down"
  | "slide-left"
  | "slide-right"
  | "pop-up"
  | "pop-down"
  | "zoom-in"
  | "zoom-out"
  | "typewriter"
  | "rotation"
  | "flip"
  | "spin";

export interface CanonicalAnimationMeta {
  readonly kind: CanonicalAnimationKind;
  readonly name: string | null;
  readonly phase: "in" | "loop" | "out";
  readonly progress: number;
  readonly easing: string;
  readonly delayMs: number;
  readonly durationMs: number;
  readonly order: number;
}

export interface CanonicalAnimOutput {
  readonly opacity: number;
  readonly offsetX: number;
  readonly offsetY: number;
  readonly scale: number;
  readonly rotationDeg: number;
  readonly blur: number;
}

export type CanonicalBlendMode =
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
  | "exclusion"
  | "hue"
  | "saturation"
  | "color"
  | "luminosity";

export interface CanonicalSchemaVersion {
  readonly schemaMajor: number;
  readonly schemaMinor: number;
  readonly schemaPatch: number;
}

export interface CanonicalTypography {
  readonly fontFamily: string;
  readonly fontSize: number;
  readonly fontWeight: number;
  readonly fontStyle: "normal" | "italic" | "oblique";
  readonly letterSpacing: number;
  readonly lineHeight: number;
  readonly wordSpacing: number;
  readonly textAlign: "left" | "center" | "right" | "justify";
  readonly writingMode: "horizontal-tb" | "vertical-rl" | "vertical-lr";
  readonly textTransform: "none" | "uppercase" | "lowercase" | "capitalize";
  readonly wordBreak: "normal" | "break-all" | "keep-all";
  readonly maxWidth: number;
  readonly color: CanonicalColor;
  readonly underline: boolean;
  readonly strikethrough: boolean;
  readonly backgroundColor: string | null;
  readonly backgroundOpacity: number;
  readonly borderRadius: number;
  readonly padding: number;
  readonly border: CanonicalBorder | null;
  readonly boxShadow: CanonicalShadow | null;
  readonly stroke: CanonicalStroke | null;
  readonly glow: CanonicalGlow | null;
  readonly textGradient: CanonicalGradient | null;
  readonly backgroundGradient: CanonicalGradient | null;
}

export interface CanonicalWord {
  readonly index: number;
  readonly text: string;
  readonly startMs: number;
  readonly endMs: number;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly lineIndex: number;
  readonly positionInLine: number;
  readonly lineWordCount: number;
  readonly fontFamily: string;
  readonly fontSize: number;
  readonly fontWeight: number;
  readonly fontStyle: "normal" | "italic" | "oblique";
  readonly letterSpacing: number;
  readonly lineHeight: number;
  readonly wordSpacing: number;
  readonly textAlign: "left" | "center" | "right" | "justify";
  readonly underline: boolean;
  readonly strikethrough: boolean;
  readonly fillColor: CanonicalColor;
  readonly fillGradient: CanonicalGradient | null;
  readonly backgroundGradient: CanonicalGradient | null;
  readonly stroke: CanonicalStroke | null;
  readonly shadow: CanonicalShadow | null;
  readonly glow: CanonicalGlow | null;
  readonly backgroundColor: string | null;
  readonly backgroundOpacity: number;
  readonly borderRadius: number;
  readonly padding: number;
  readonly border: CanonicalBorder | null;
  readonly opacity: number;
  readonly rotationDeg: number;
  readonly scale: number;
  readonly offsetX: number;
  readonly offsetY: number;
  readonly skewXDeg: number;
  readonly skewYDeg: number;
  readonly anchorX: number;
  readonly anchorY: number;
  readonly blur: number;
  readonly isActive: boolean;
  readonly isAppeared: boolean;
  readonly isKeyword: boolean;
  readonly isPower: boolean;
  readonly highlight: CanonicalHighlight | null;
  readonly reveal: CanonicalReveal | null;
  readonly blendMode: CanonicalBlendMode;
  readonly clipOpacity: number;
  readonly clipTransform: CanonicalTransform2D;
  readonly animation: CanonicalAnimationMeta | null;
  readonly animOutput: CanonicalAnimOutput;
}

export interface CanonicalLineMetric {
  readonly lineIndex: number;
  readonly height: number;
  readonly width: number;
  readonly startX: number;
  readonly startY: number;
  readonly wordCount: number;
}

export interface CanonicalBounds4 {
  readonly x0: number;
  readonly y0: number;
  readonly x1: number;
  readonly y1: number;
}

export interface CanonicalLayout {
  readonly version: number;
  readonly boxWidth: number;
  readonly boxHeight: number;
  readonly baseline: number;
  readonly contentBounds: CanonicalBounds4;
  readonly pivot: { readonly x: number; readonly y: number };
  readonly lineMetrics: readonly CanonicalLineMetric[];
  readonly lineCount: number;
  readonly wordCount: number;
  readonly layoutHash: string;
}

export interface CanonicalTextFrame {
  readonly schemaVersion: CanonicalSchemaVersion;
  readonly canonicalTypography: CanonicalTypography;
  readonly canonicalWords: readonly CanonicalWord[];
  readonly layout: CanonicalLayout;
}

export const SCHEMA_VERSION: CanonicalSchemaVersion = Object.freeze({
  schemaMajor: 1,
  schemaMinor: 1,
  schemaPatch: 0,
});

// ─── Color parsing ──────────────────────────────────────────────────────────
// The evaluator resolves editor color strings to canonical RGBA exactly once.

const WHITE: CanonicalColor = { r: 255, g: 255, b: 255, a: 255 };

export function parseColor(color: string): CanonicalColor {
  const value = color?.trim() ?? "";
  if (value.startsWith("#")) {
    const hex = value.slice(1);
    if (hex.length === 3) {
      const [r, g, b] = hex.split("").map((c) => parseInt(c + c, 16));
      if ([r, g, b].every((n) => Number.isFinite(n))) return { r, g, b, a: 255 };
      return WHITE;
    }
    if (hex.length === 6) {
      const r = parseInt(hex.slice(0, 2), 16);
      const g = parseInt(hex.slice(2, 4), 16);
      const b = parseInt(hex.slice(4, 6), 16);
      if ([r, g, b].every((n) => Number.isFinite(n))) return { r, g, b, a: 255 };
      return WHITE;
    }
    if (hex.length === 8) {
      const r = parseInt(hex.slice(0, 2), 16);
      const g = parseInt(hex.slice(2, 4), 16);
      const b = parseInt(hex.slice(4, 6), 16);
      const a = parseInt(hex.slice(6, 8), 16);
      if ([r, g, b, a].every((n) => Number.isFinite(n))) return { r, g, b, a };
      return WHITE;
    }
    return WHITE;
  }
  const rgba = value.match(/rgba?\(\s*([0-9.]+)[,\s]+([0-9.]+)[,\s]+([0-9.]+)(?:[,\s/]+([0-9.]+))?\s*\)/i);
  if (rgba) {
    const r = clampChannel(Math.round(Number(rgba[1])));
    const g = clampChannel(Math.round(Number(rgba[2])));
    const b = clampChannel(Math.round(Number(rgba[3])));
    const a = rgba[4] === undefined ? 255 : clampChannel(Math.round(Number(rgba[4]) * 255));
    return { r, g, b, a };
  }
  return WHITE;
}

function clampChannel(n: number): number {
  return Math.max(0, Math.min(255, n));
}

// ─── Serializers ────────────────────────────────────────────────────────────
// Inputs are the semantic values produced by the evaluator. Fields the owning
// phase has not yet computed emit their frozen resolved default (see
// field-inventory.json) so the output is ALWAYS fully populated.

export interface CanonicalTypographyInput {
  readonly fontFamily: string;
  readonly fontSize: number;
  readonly fontWeight: number;
  readonly fontStyle: "normal" | "italic" | "oblique";
  readonly letterSpacing: number;
  readonly lineHeight: number;
  readonly wordSpacing: number;
  readonly textAlign: "left" | "center" | "right" | "justify";
  readonly writingMode: "horizontal-tb" | "vertical-rl" | "vertical-lr";
  readonly textTransform: "none" | "uppercase" | "lowercase" | "capitalize";
  readonly wordBreak: "normal" | "break-all" | "keep-all";
  readonly maxWidth: number;
  readonly color: string;
  readonly underline: boolean;
  readonly strikethrough: boolean;
  readonly backgroundColor: string | null;
  readonly backgroundOpacity: number;
  readonly borderRadius: number;
  readonly padding: number;
  readonly border: CanonicalBorder | null;
  readonly boxShadow: CanonicalShadow | null;
  readonly stroke: CanonicalStroke | null;
  readonly glow: CanonicalGlow | null;
  readonly textGradient: CanonicalGradient | null;
  readonly backgroundGradient: CanonicalGradient | null;
}

export function serializeCanonicalTypography(input: CanonicalTypographyInput): CanonicalTypography {
  return {
    fontFamily: input.fontFamily,
    fontSize: input.fontSize,
    fontWeight: input.fontWeight,
    fontStyle: input.fontStyle,
    letterSpacing: input.letterSpacing,
    lineHeight: input.lineHeight,
    wordSpacing: input.wordSpacing,
    textAlign: input.textAlign,
    writingMode: input.writingMode,
    textTransform: input.textTransform,
    wordBreak: input.wordBreak,
    maxWidth: input.maxWidth,
    color: parseColor(input.color),
    underline: input.underline,
    strikethrough: input.strikethrough,
    backgroundColor: input.backgroundColor,
    backgroundOpacity: input.backgroundOpacity,
    borderRadius: input.borderRadius,
    padding: input.padding,
    border: input.border,
    boxShadow: input.boxShadow,
    stroke: input.stroke,
    glow: input.glow,
    textGradient: input.textGradient,
    backgroundGradient: input.backgroundGradient ?? null,
  };
}

export interface CanonicalWordInput {
  readonly index: number;
  readonly text: string;
  readonly startMs: number;
  readonly endMs: number;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly lineIndex: number;
  readonly positionInLine: number;
  readonly lineWordCount: number;
  readonly fontFamily: string;
  readonly fontSize: number;
  readonly fontWeight: number;
  readonly fontStyle: "normal" | "italic" | "oblique";
  readonly letterSpacing: number;
  readonly lineHeight: number;
  readonly wordSpacing: number;
  readonly textAlign: "left" | "center" | "right" | "justify";
  readonly underline: boolean;
  readonly strikethrough: boolean;
  readonly fillColor: string;
  readonly fillGradient?: CanonicalGradient | null;
  readonly backgroundGradient?: CanonicalGradient | null;
  readonly stroke?: CanonicalStroke | null;
  readonly shadow?: CanonicalShadow | null;
  readonly glow?: CanonicalGlow | null;
  readonly backgroundColor?: string | null;
  readonly backgroundOpacity?: number;
  readonly borderRadius?: number;
  readonly padding?: number;
  readonly border?: CanonicalBorder | null;
  readonly opacity?: number;
  readonly rotationDeg?: number;
  readonly scale?: number;
  readonly offsetX?: number;
  readonly offsetY?: number;
  readonly skewXDeg?: number;
  readonly skewYDeg?: number;
  readonly anchorX?: number;
  readonly anchorY?: number;
  readonly blur?: number;
  readonly isActive: boolean;
  readonly isAppeared: boolean;
  readonly isKeyword: boolean;
  readonly isPower: boolean;
  readonly highlight?: CanonicalHighlight | null;
  readonly reveal?: CanonicalReveal | null;
  readonly blendMode?: CanonicalBlendMode;
  readonly clipOpacity?: number;
  readonly clipTransform?: CanonicalTransform2D;
  readonly animation?: CanonicalAnimationMeta | null;
  readonly animOutput?: CanonicalAnimOutput;
}

const DEFAULT_TRANSFORM: CanonicalTransform2D = Object.freeze({
  x: 0,
  y: 0,
  scaleX: 1,
  scaleY: 1,
  rotate: 0,
  anchorX: 0.5,
  anchorY: 0.5,
  flipX: false,
  flipY: false,
});

const DEFAULT_ANIM_OUTPUT: CanonicalAnimOutput = Object.freeze({
  opacity: 1,
  offsetX: 0,
  offsetY: 0,
  scale: 1,
  rotationDeg: 0,
  blur: 0,
});

export function serializeCanonicalWord(input: CanonicalWordInput): CanonicalWord {
  return {
    index: input.index,
    text: input.text,
    startMs: input.startMs,
    endMs: input.endMs,
    x: input.x,
    y: input.y,
    width: input.width,
    height: input.height,
    lineIndex: input.lineIndex,
    positionInLine: input.positionInLine,
    lineWordCount: input.lineWordCount,
    fontFamily: input.fontFamily,
    fontSize: input.fontSize,
    fontWeight: input.fontWeight,
    fontStyle: input.fontStyle,
    letterSpacing: input.letterSpacing,
    lineHeight: input.lineHeight,
    wordSpacing: input.wordSpacing,
    textAlign: input.textAlign,
    underline: input.underline,
    strikethrough: input.strikethrough,
    fillColor: parseColor(input.fillColor),
    fillGradient: input.fillGradient ?? null,
    backgroundGradient: input.backgroundGradient ?? null,
    stroke: input.stroke ?? null,
    shadow: input.shadow ?? null,
    glow: input.glow ?? null,
    backgroundColor: input.backgroundColor ?? null,
    backgroundOpacity: input.backgroundOpacity ?? 0,
    borderRadius: input.borderRadius ?? 0,
    padding: input.padding ?? 0,
    border: input.border ?? null,
    opacity: input.opacity ?? 1,
    rotationDeg: input.rotationDeg ?? 0,
    scale: input.scale ?? 1,
    offsetX: input.offsetX ?? 0,
    offsetY: input.offsetY ?? 0,
    skewXDeg: input.skewXDeg ?? 0,
    skewYDeg: input.skewYDeg ?? 0,
    anchorX: input.anchorX ?? 0.5,
    anchorY: input.anchorY ?? 0.5,
    blur: input.blur ?? 0,
    isActive: input.isActive,
    isAppeared: input.isAppeared,
    isKeyword: input.isKeyword,
    isPower: input.isPower,
    highlight: input.highlight ?? null,
    reveal: input.reveal ?? null,
    blendMode: input.blendMode ?? "normal",
    clipOpacity: input.clipOpacity ?? 1,
    clipTransform: input.clipTransform ?? DEFAULT_TRANSFORM,
    animation: input.animation ?? null,
    animOutput: input.animOutput ?? DEFAULT_ANIM_OUTPUT,
  };
}

export function serializeCanonicalLayout(layout: {
  readonly version: number;
  readonly boxWidth: number;
  readonly boxHeight: number;
  readonly baseline: number;
  readonly contentBounds: { readonly x0: number; readonly y0: number; readonly x1: number; readonly y1: number };
  readonly pivot: { readonly x: number; readonly y: number };
  readonly lineMetrics: readonly { readonly lineIndex: number; readonly height: number; readonly width: number; readonly startX: number; readonly startY: number; readonly wordCount: number }[];
  readonly lineCount: number;
  readonly wordCount: number;
  readonly layoutHash: string;
}): CanonicalLayout {
  return {
    version: layout.version,
    boxWidth: layout.boxWidth,
    boxHeight: layout.boxHeight,
    baseline: layout.baseline,
    contentBounds: { ...layout.contentBounds },
    pivot: { ...layout.pivot },
    lineMetrics: layout.lineMetrics.map((lm) => ({ ...lm })),
    lineCount: layout.lineCount,
    wordCount: layout.wordCount,
    layoutHash: layout.layoutHash,
  };
}

export function serializeCanonicalTextFrame(
  canonicalTypography: CanonicalTypography,
  canonicalWords: readonly CanonicalWord[],
  layout: CanonicalLayout | null
): CanonicalTextFrame {
  if (!layout) {
    throw new Error("serializeCanonicalTextFrame: layout is required (TRANSFORM_CONTRACT.md §3)");
  }
  return {
    schemaVersion: { ...SCHEMA_VERSION },
    canonicalTypography,
    canonicalWords,
    layout,
  };
}
