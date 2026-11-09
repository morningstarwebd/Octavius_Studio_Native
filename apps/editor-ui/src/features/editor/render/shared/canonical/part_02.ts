// Part 2 of the split module (mechanical; logic unchanged).
import type { CanonicalLayout, CanonicalTextFrame, CanonicalTypography, CanonicalWord, CanonicalWordInput } from "./part_01";
import { DEFAULT_ANIM_OUTPUT, DEFAULT_TRANSFORM, SCHEMA_VERSION, parseColor } from "./part_01";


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
