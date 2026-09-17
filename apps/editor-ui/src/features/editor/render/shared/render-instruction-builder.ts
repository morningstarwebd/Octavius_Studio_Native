/**
 * render/shared/render-instruction-builder.ts — Pure function: EvaluatedScene → RenderInstruction[]
 *
 * This is a pure function with no side effects.
 * Given an EvaluatedScene and resolved media, it produces RenderInstruction[].
 * The renderer executes these instructions without evaluating anything.
 *
 * Testable independently: no renderer required.
 */

import type { EvaluatedScene, EvaluatedClip } from "./evaluated-scene";
import type { RenderInstruction } from "./render-instruction";
import type { CanonicalColor, CanonicalGradient, CanonicalShadow, CanonicalStroke } from "./canonical";

// ─── Media Frame (resolved video/image source) ────────────────────────────

export interface MediaFrame {
  readonly nodeId: string;
  readonly image: CanvasImageSource;
  readonly timestampMs: number;
}

// ─── Build Render Instructions ────────────────────────────────────────────

export function buildRenderInstructions(
  scene: EvaluatedScene,
  media: readonly MediaFrame[],
): RenderInstruction[] {
  const mediaMap = new Map(media.map((m) => [m.nodeId, m]));
  const instructions: RenderInstruction[] = [];

  for (const clip of scene.clips) {
    if (!clip.visible) continue;

    const style = clip.resolvedRenderStyle;
    const mediaFrame = mediaMap.get(clip.clipId);

    const base = buildBaseInstruction(clip, style, scene, mediaFrame?.image ?? null);

    switch (clip.type) {
      case "video": {
        if (!clip.media?.src) break;
        instructions.push({
          ...base,
          kind: "drawVideo",
          src: clip.media.src,
          localTimeMs: scene.timeMs - clip.media.trimFrom,
        } as RenderInstruction);
        break;
      }
      case "image": {
        if (!clip.media?.src) break;
        instructions.push({
          ...base,
          kind: "drawImage",
          src: clip.media.src,
        } as RenderInstruction);
        break;
      }
      case "text":
      case "caption": {
        if (!clip.typography) break;
        const words = buildCaptionWords(clip);
        instructions.push({
          ...base,
          kind: "drawText",
          text: "",
          typography: {
            fontFamily: clip.typography.fontFamily,
            fontWeight: clip.typography.fontWeight,
            fontStyle: clip.typography.fontStyle,
            fontSize: typeof clip.typography.fontSize === "number"
              ? clip.typography.fontSize
              : parseFloat(String(clip.typography.fontSize)) || 24,
            color: clip.typography.color,
            textAlign: clip.typography.textAlign,
            textShadow: clip.typography.textShadow,
            WebkitTextStroke: clip.typography.WebkitTextStroke,
            paintOrder: clip.typography.paintOrder,
            backgroundImage: clip.typography.backgroundImage ?? null,
            backgroundClip: clip.typography.backgroundClip ?? null,
            WebkitBackgroundClip: clip.typography.WebkitBackgroundClip ?? null,
            WebkitTextFillColor: clip.typography.WebkitTextFillColor ?? null,
            padding: clip.typography.padding ?? null,
            backgroundColor: clip.typography.backgroundColor ?? null,
            borderRadius: clip.typography.borderRadius ?? null,
            border: clip.typography.border ?? null,
          },
          words,
          staticTransform: {
            width: clip.transform.width,
            height: clip.transform.height,
          },
          layout: clip.captionLayoutResult
            ? {
                pivotX: clip.captionLayoutResult.pivot.x,
                pivotY: clip.captionLayoutResult.pivot.y,
                boxWidth: clip.captionLayoutResult.boxWidth,
                boxHeight: clip.captionLayoutResult.boxHeight,
              }
            : null,
        } as RenderInstruction);
        break;
      }
    }
  }

  return instructions.sort((a, b) => a.renderOrder - b.renderOrder);
}

// ─── Helpers ──────────────────────────────────────────────────────────────

function buildBaseInstruction(
  clip: EvaluatedClip,
  style: EvaluatedClip["resolvedRenderStyle"],
  scene: EvaluatedScene,
  image: CanvasImageSource | null,
): Omit<RenderInstruction, "kind" | "src" | "localTimeMs" | "typography" | "words" | "staticTransform" | "text"> {
  return {
    renderOrder: clip.zIndex,
    nodeId: clip.clipId,
    opacity: clip.compositing.opacity,
    transitionOpacity: clip.transitionOpacity,
    filter: filtersToCssString(style.filters),
    image,
    transform: {
      x: clip.transform.x,
      y: clip.transform.y,
      scaleX: clip.transform.scaleX,
      scaleY: clip.transform.scaleY,
      rotate: clip.transform.rotate,
      anchorX: clip.transform.anchorX,
      anchorY: clip.transform.anchorY,
      width: clip.transform.width,
      height: clip.transform.height,
    },
    crop: clip.crop
      ? {
          top: clip.crop.top,
          right: clip.crop.right,
          bottom: clip.crop.bottom,
          left: clip.crop.left,
        }
      : null,
  };
}

function filtersToCssString(filters: readonly { kind: string; value: number }[]): string {
  if (filters.length === 0) return "";
  return filters
    .map((f) => {
      switch (f.kind) {
        case "blur":
          return `blur(${f.value}px)`;
        case "brightness":
          return `brightness(${f.value})`;
        case "contrast":
          return `contrast(${f.value})`;
        case "saturate":
          return `saturate(${f.value})`;
        case "hue-rotate":
          return `hue-rotate(${f.value}deg)`;
        case "sepia":
          return `sepia(${f.value})`;
        case "grayscale":
          return `grayscale(${f.value})`;
        case "invert":
          return `invert(${f.value})`;
        default:
          return `${f.kind}(${f.value})`;
      }
    })
    .join(" ");
}

function buildCaptionWords(
  clip: EvaluatedClip,
): readonly {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
  isActive: boolean;
  color: string;
  opacity: number;
  fontSize: number;
  fontWeight: string | number;
  fontStyle: string;
  fontFamily: string;
  textShadow: string;
  stroke: string;
  gradient: string | null;
  scale: number;
  translateX: number;
  translateY: number;
  blur: number;
}[] {
  // The export path carries the FULLY-RESOLVED canonical word from the
  // headless evaluator. The renderer is dumb: it maps canonical fields to
  // draw calls, it never re-computes layout or animation.
  if (!clip.canonicalWords || clip.canonicalWords.length === 0) return [];

  return clip.canonicalWords.map((w) => ({
    text: w.text,
    x: w.x,
    y: w.y,
    width: w.width,
    height: w.height,
    isActive: w.isActive,
    color: canonicalColorToCss(w.fillColor),
    opacity: w.opacity,
    fontSize: w.fontSize,
    fontWeight: w.fontWeight,
    fontStyle: w.fontStyle,
    fontFamily: w.fontFamily,
    textShadow: w.shadow ? canonicalShadowToCss(w.shadow) : "none",
    stroke: w.stroke ? canonicalStrokeToCss(w.stroke) : "none",
    gradient: w.fillGradient ? canonicalGradientToCss(w.fillGradient) : null,
    scale: w.scale,
    translateX: w.offsetX,
    translateY: w.offsetY,
    blur: w.blur,
    underline: w.underline,
    strikethrough: w.strikethrough,
    backgroundColor: w.backgroundColor ?? null,
    backgroundOpacity: w.backgroundOpacity,
    borderRadius: w.borderRadius,
    padding: w.padding,
    borderWidth: w.border?.width ?? 0,
    borderColor: w.border ? canonicalColorToCss(w.border.color) : null,
    boxShadow: w.shadow
      ? {
          x: w.shadow.x,
          y: w.shadow.y,
          blur: w.shadow.blur,
          color: canonicalColorToCss(w.shadow.color),
        }
      : null,
  }));
}

// ─── Canonical → renderer CSS string mapping (pure, renderer-side) ────────

function canonicalColorToCss(c: CanonicalColor): string {
  return `rgba(${c.r}, ${c.g}, ${c.b}, ${c.a})`;
}

function canonicalShadowToCss(s: CanonicalShadow): string {
  return `${s.x}px ${s.y}px ${s.blur}px ${canonicalColorToCss(s.color)}`;
}

function canonicalStrokeToCss(s: CanonicalStroke): string {
  return `${s.width}px ${canonicalColorToCss(s.color)}`;
}

function canonicalGradientToCss(g: CanonicalGradient): string {
  const stops = g.stops
    .map((stop) => `${canonicalColorToCss(stop.color)} ${stop.position}%`)
    .join(", ");
  return `linear-gradient(${g.angle}deg, ${stops})`;
}
