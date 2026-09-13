/**
 * TextFeature — evaluates typography for text clips.
 */

import type { FeaturePlugin, ValidationResult } from "../feature-registry";
import type { EvaluableClip } from "../evaluation-input";
import type { EvaluatedTypography } from "../preview-evaluation";

// Reuse the existing typography evaluation from preview-evaluation.ts
// We'll import it dynamically to avoid circular deps

export class TextFeature implements FeaturePlugin {
  readonly name = "text";
  readonly clipTypes = ["text"];

  evaluate(_context: { clip: EvaluableClip; timeMs: number }, clip: EvaluableClip): EvaluatedTypography {
    return evaluateTextTypography(clip.details);
  }

  validate(_clip: EvaluableClip): ValidationResult {
    return { valid: true };
  }
}

/**
 * Evaluate typography from clip details.
 * Extracted from preview-evaluation.ts evaluateTypography() for reuse.
 */
function evaluateTextTypography(details: Record<string, unknown>): EvaluatedTypography {
  const effects = (details as Record<string, unknown>).effects as
    | {
        shadow?: {
          enabled: boolean;
          layers: Array<{
            x: number;
            y: number;
            blur: number;
            color: string;
            opacity?: number;
            enabled?: boolean;
          }>;
        };
        glow?: {
          enabled: boolean;
          layers: Array<{
            color: string;
            blur: number;
            intensity?: number;
            opacity?: number;
            enabled?: boolean;
          }>;
        };
        stroke?: {
          enabled: boolean;
          layers: Array<{
            color: string;
            width: number;
            opacity?: number;
            enabled?: boolean;
          }>;
        };
      }
    | undefined;

  const boxShadow = details.boxShadow as
    | { x: number; y: number; blur: number; color: string }
    | undefined;
  const glow = details.glow as
    | { enabled?: boolean; color?: string; blur?: number; opacity?: number }
    | undefined;

  // Text shadows
  const textShadows: string[] = [];
  if (effects?.shadow?.enabled) {
    for (const l of effects.shadow.layers ?? []) {
      if (l.enabled === false) continue;
      const color = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 0.5);
      textShadows.push(`${l.x}px ${l.y}px ${l.blur}px ${color}`);
    }
  } else if (boxShadow) {
    textShadows.push(
      `${boxShadow.x}px ${boxShadow.y}px ${boxShadow.blur}px ${boxShadow.color}`,
    );
  }
  if (effects?.glow?.enabled) {
    for (const l of effects.glow.layers ?? []) {
      if (l.enabled === false) continue;
      const intensity = l.intensity ?? 1;
      // Spread widens the shared radius before the ×0.5 second pass —
      // mirrors the native GlowIR emission.
      const r = l.blur * intensity + ((l as { spread?: number }).spread ?? 0);
      const color = applyOpacityToColor(l.color ?? "#FFFFFF", l.opacity ?? 1);
      textShadows.push(
        `0 0 ${r}px ${color}, 0 0 ${r * 0.5}px ${color}`,
      );
    }
  } else if (glow?.enabled) {
    textShadows.push(
      `0 0 ${glow.blur ?? 18}px ${applyOpacityToColor(glow.color ?? "#c4b5fd", glow.opacity ?? 1)}`,
    );
  }

  // Stroke
  let strokeColor = "transparent";
  let strokeWidth = 0;
  if (effects?.stroke?.enabled) {
    for (const l of effects.stroke.layers ?? []) {
      if (l.enabled === false) continue;
      strokeColor = l.color;
      strokeWidth = l.width;
      break;
    }
  } else if ((details.borderWidth as number) > 0) {
    strokeColor = (details.borderColor as string) || "transparent";
    strokeWidth = details.borderWidth as number;
  }

  // Gradient
  const gradient = details.textGradient as
    | {
        enabled?: boolean;
        type?: string;
        colorA?: string;
        colorB?: string;
        angle?: number;
        gradient?: string;
      }
    | undefined;
  const gradientBackground =
    gradient?.gradient ||
    (gradient?.type === "radial"
      ? `radial-gradient(circle, ${gradient.colorA || "#ffffff"}, ${gradient.colorB || "#c4b5fd"})`
      : `linear-gradient(${gradient?.angle ?? 90}deg, ${gradient?.colorA || "#ffffff"}, ${gradient?.colorB || "#c4b5fd"})`);

  // Box background
  const useBoxBackground = Boolean((details as Record<string, unknown>).boxBackgroundEnabled);
  const boxColor = (details as Record<string, unknown>).boxColor as string | undefined;
  const boxOpacity =
    (details as Record<string, unknown>).boxOpacity !== undefined
      ? Number((details as Record<string, unknown>).boxOpacity)
      : 0.8;
  const boxPadX = ((details as Record<string, unknown>).boxPaddingX as number) ?? 16;
  const boxPadY = ((details as Record<string, unknown>).boxPaddingY as number) ?? 16;
  const boxRadius = ((details as Record<string, unknown>).boxRadius as number) ?? 8;
  const boxRadiusTL = ((details as Record<string, unknown>).boxRadiusTL as number) ?? boxRadius;
  const boxRadiusTR = ((details as Record<string, unknown>).boxRadiusTR as number) ?? boxRadius;
  const boxRadiusBL = ((details as Record<string, unknown>).boxRadiusBL as number) ?? boxRadius;
  const boxRadiusBR = ((details as Record<string, unknown>).boxRadiusBR as number) ?? boxRadius;
  const boxBlur = ((details as Record<string, unknown>).boxBlur as number) ?? 0;
  const boxBorderWidth = ((details as Record<string, unknown>).boxBorderWidth as number) ?? 0;
  const boxBorderColor = ((details as Record<string, unknown>).boxBorderColor as string) ?? "#ffffff";
  const boxRgba =
    useBoxBackground && boxColor
      ? applyOpacityToColor(boxColor, boxOpacity)
      : undefined;

  return {
    fontFamily: (details.fontFamily as string) || "Inter",
    fontWeight: (details.fontWeight as string | number) || "normal",
    fontStyle: (details.fontStyle as string) || "normal",
    fontSize: (details.fontSize as number | string) || "16px",
    lineHeight: (details.lineHeight as string | number) || "normal",
    letterSpacing: (details.letterSpacing as string | number) || "normal",
    wordSpacing: (details.wordSpacing as string | number) || "normal",
    textAlign: (details.textAlign as string) || "left",
    color: (details.color as string) || "#000000",
    textShadow: textShadows.join(", "),
    WebkitTextStroke: strokeWidth ? `${strokeWidth}px ${strokeColor}` : "none",
    paintOrder: "stroke fill",
    textTransform: (details.textTransform as string) || "none",
    wordWrap: (details.wordWrap as string) || "break-word",
    wordBreak: (details.wordBreak as string) || "normal",
    direction: (details.direction as string) || "ltr",
    writingMode: (details.writingMode as string) || "horizontal-tb",
    maxWidth: (details.maxWidth as number | string) || (details.width as number | string) || 600,
    textDecoration: (details.textDecoration as string) || "none",
    backgroundImage: gradient?.enabled ? gradientBackground : undefined,
    backgroundClip: gradient?.enabled ? "text" : undefined,
    WebkitBackgroundClip: gradient?.enabled ? "text" : undefined,
    WebkitTextFillColor: gradient?.enabled ? "transparent" : undefined,
    padding: useBoxBackground ? `${boxPadY}px ${boxPadX}px` : undefined,
    backgroundColor: useBoxBackground ? boxRgba : undefined,
    borderRadius: useBoxBackground
      ? `${boxRadiusTL}px ${boxRadiusTR}px ${boxRadiusBR}px ${boxRadiusBL}px`
      : undefined,
    border:
      useBoxBackground && boxBorderWidth > 0
        ? `${boxBorderWidth}px solid ${boxBorderColor}`
        : undefined,
    backdropFilter:
      useBoxBackground && boxBlur > 0 ? `blur(${boxBlur}px)` : undefined,
    WebkitBackdropFilter:
      useBoxBackground && boxBlur > 0 ? `blur(${boxBlur}px)` : undefined,
  };
}

function applyOpacityToColor(color: string, opacity: number): string {
  if (opacity === undefined || opacity === null) return color;
  const o = Math.max(0, Math.min(1, Number(opacity)));
  if (color.startsWith("#")) {
    const hex = color.slice(1);
    const expanded =
      hex.length === 3
        ? hex
            .split("")
            .map((c) => c + c)
            .join("")
        : hex;
    if (expanded.length !== 6) return color;
    const r = parseInt(expanded.slice(0, 2), 16);
    const g = parseInt(expanded.slice(2, 4), 16);
    const b = parseInt(expanded.slice(4, 6), 16);
    return `rgba(${r}, ${g}, ${b}, ${o})`;
  }
  if (color.startsWith("rgb(")) {
    return color.replace("rgb(", "rgba(").replace(")", `, ${o})`);
  }
  if (color.startsWith("rgba(")) {
    return color.replace(/,[\s]*[0-9.]+\)$/, `, ${o})`);
  }
  return color;
}
