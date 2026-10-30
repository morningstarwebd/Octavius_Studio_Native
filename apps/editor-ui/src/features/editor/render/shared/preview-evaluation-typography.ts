/**
 * render/shared/preview-evaluation-typography.ts — text/caption style resolution.
 *
 * Turns a clip's `details.effects` (shadow, glow, stroke, outline), box
 * background and gradient settings into the canonical typography object both
 * renderers consume. Split from `preview-evaluation.ts` (plan §437).
 */

import { buildCaptionBoxStyle } from "./caption-box-style";
import type { EvaluatedTypography } from "./preview-evaluation-types";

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

export function evaluateTypography(
  details: Record<string, unknown>
): EvaluatedTypography {
  const effects = (details as any).effects as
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
        outline?: {
          enabled: boolean;
          layers: Array<{
            color: string;
            width: number;
            offset?: number;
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
      `${boxShadow.x}px ${boxShadow.y}px ${boxShadow.blur}px ${boxShadow.color}`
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
        `0 0 ${r}px ${color}, 0 0 ${r * 0.5}px ${color}`
      );
    }
  } else if (glow?.enabled) {
    textShadows.push(
      `0 0 ${glow.blur ?? 18}px ${applyOpacityToColor(glow.color ?? "#c4b5fd", glow.opacity ?? 1)}`
    );
  }

  // Stroke
  let strokeColor = "transparent";
  let strokeWidth = 0;
  if (effects?.stroke?.enabled) {
    for (const l of effects.stroke.layers ?? []) {
      if (l.enabled === false) continue;
      strokeColor = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 1);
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
  const useBoxBackground = Boolean((details as any).boxBackgroundEnabled);
  const boxColor = (details as any).boxColor as string | undefined;
  const boxOpacity =
    (details as any).boxOpacity !== undefined
      ? Number((details as any).boxOpacity)
      : 0.8;
  const boxPadX = ((details as any).boxPaddingX as number) ?? 16;
  const boxPadY = ((details as any).boxPaddingY as number) ?? 16;
  const boxRadius = ((details as any).boxRadius as number) ?? 8;
  const boxRadiusTL = ((details as any).boxRadiusTL as number) ?? boxRadius;
  const boxRadiusTR = ((details as any).boxRadiusTR as number) ?? boxRadius;
  const boxRadiusBL = ((details as any).boxRadiusBL as number) ?? boxRadius;
  const boxRadiusBR = ((details as any).boxRadiusBR as number) ?? boxRadius;
  const boxBlur = ((details as any).boxBlur as number) ?? 0;
  const boxBorderWidth = ((details as any).boxBorderWidth as number) ?? 0;
  const boxBorderColor = ((details as any).boxBorderColor as string) ?? "#ffffff";
  const boxStyle = buildCaptionBoxStyle({
    enabled: useBoxBackground,
    fillType: (((details as any).boxStyle as string) ?? "solid") as
      | "solid"
      | "gradient"
      | "glass",
    solidColor: boxColor ?? "",
    solidOpacity: boxOpacity,
    gradientColorA: (details as any).boxGradientColorA as string | undefined,
    gradientColorB: (details as any).boxGradientColorB as string | undefined,
    gradientAngle: (details as any).boxGradientAngle as number | undefined,
    gradientType: ((details as any).boxGradientType as string | undefined) as
      | "linear"
      | "radial"
      | undefined,
    padX: boxPadX,
    padY: boxPadY,
    radiusTL: boxRadiusTL,
    radiusTR: boxRadiusTR,
    radiusBR: boxRadiusBR,
    radiusBL: boxRadiusBL,
    blur: boxBlur,
    borderWidth: boxBorderWidth,
    borderColor: boxBorderColor,
    shadow: (details as any).boxShadow2 as
      | {
          enabled?: boolean;
          color?: string;
          x?: number;
          y?: number;
          blur?: number;
          opacity?: number;
        }
      | undefined,
  });

  const boxStyleAny = boxStyle as unknown as Record<string, string | undefined>;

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
    backgroundImage: gradient?.enabled ? gradientBackground : boxStyleAny.backgroundImage,
    backgroundClip: gradient?.enabled ? "text" : undefined,
    WebkitBackgroundClip: gradient?.enabled ? "text" : undefined,
    WebkitTextFillColor: gradient?.enabled ? "transparent" : undefined,
    padding: boxStyleAny.padding,
    backgroundColor: boxStyleAny.backgroundColor,
    borderRadius: boxStyleAny.borderRadius,
    border: boxStyleAny.border,
    boxShadow: boxStyleAny.boxShadow,
    backdropFilter: boxStyleAny.backdropFilter,
    WebkitBackdropFilter: boxStyleAny.WebkitBackdropFilter,
  };
}
