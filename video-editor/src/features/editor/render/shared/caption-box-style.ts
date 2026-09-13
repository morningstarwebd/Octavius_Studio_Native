import type { CSSProperties } from "react";

/**
 * Shared caption box style computation.
 *
 * The box model (solid / gradient / glass fill, padding, radius, border,
 * backdrop blur, drop shadow) is computed ONCE here so the player renderer,
 * the edit-panel preview and the export evaluation all produce identical
 * pixels. Pure function - no DOM, no React runtime - so it is safe to use
 * from headless evaluation code.
 */

export interface CaptionBoxShadow {
  enabled?: boolean;
  color?: string;
  x?: number;
  y?: number;
  blur?: number;
  opacity?: number;
}

export type CaptionBoxFillType = "solid" | "gradient" | "glass";

export interface CaptionBoxInputs {
  /** When false, returns `{}` and nothing is painted. */
  enabled: boolean;
  fillType: CaptionBoxFillType;
  /** Resolved solid fill color (may be "transparent"). */
  solidColor: string;
  solidOpacity: number;
  gradientColorA?: string;
  gradientColorB?: string;
  gradientAngle?: number;
  gradientType?: "linear" | "radial";
  padX: number;
  padY: number;
  radiusTL: number;
  radiusTR: number;
  radiusBR: number;
  radiusBL: number;
  blur: number;
  borderWidth?: number;
  borderColor?: string;
  shadow?: CaptionBoxShadow;
  /** Scale factor (preview only) so padding/radius round crisply. */
  scale?: number;
}

export function applyOpacityToColor(color: string, opacity: number): string {
  if (!color || opacity >= 1) return color;
  if (color.startsWith("#") && color.length === 7) {
    const r = parseInt(color.slice(1, 3), 16);
    const g = parseInt(color.slice(3, 5), 16);
    const b = parseInt(color.slice(5, 7), 16);
    return `rgba(${r}, ${g}, ${b}, ${opacity})`;
  }
  return color;
}

export function buildCaptionBoxStyle(inputs: CaptionBoxInputs): CSSProperties {
  const {
    enabled,
    fillType,
    solidColor,
    solidOpacity,
    gradientColorA,
    gradientColorB,
    gradientAngle,
    gradientType,
    padX,
    padY,
    radiusTL,
    radiusTR,
    radiusBR,
    radiusBL,
    blur,
    borderWidth,
    borderColor,
    shadow,
    scale = 1,
  } = inputs;

  if (!enabled) return {};

  const rounded = (v: number) =>
    scale === 1 ? v : Math.max(1, Math.round(v * scale));

  let backgroundColor: string | undefined;
  if (fillType === "glass") {
    backgroundColor = `rgba(255, 255, 255, ${solidOpacity * 0.15})`;
  } else if (fillType === "solid") {
    backgroundColor =
      solidColor && solidColor !== "transparent"
        ? applyOpacityToColor(solidColor, solidOpacity)
        : undefined;
  }

  const gradientOn =
    fillType === "gradient" && (gradientColorA || gradientColorB);
  const backgroundImage =
    gradientOn && gradientColorA && gradientColorB
      ? gradientType === "radial"
        ? `radial-gradient(circle, ${gradientColorA}, ${gradientColorB})`
        : `linear-gradient(${gradientAngle ?? 90}deg, ${gradientColorA}, ${gradientColorB})`
      : undefined;

  const boxShadow =
    shadow?.enabled
      ? `${shadow.x ?? 0}px ${shadow.y ?? 0}px ${shadow.blur ?? 0}px ${applyOpacityToColor(
          shadow.color ?? "#000000",
          shadow.opacity ?? 1,
        )}`
      : undefined;

  const blurOn = blur > 0 || fillType === "glass";
  const backdropFilter = blurOn
    ? `blur(${fillType === "glass" ? Math.max(blur, 12) : blur}px)`
    : undefined;

  return {
    backgroundColor,
    backgroundImage,
    boxShadow,
    backdropFilter,
    WebkitBackdropFilter: backdropFilter,
    borderRadius: `${rounded(radiusTL)}px ${rounded(radiusTR)}px ${rounded(
      radiusBR,
    )}px ${rounded(radiusBL)}px`,
    border:
      borderWidth && borderWidth > 0
        ? `${borderWidth}px solid ${borderColor ?? "#ffffff"}`
        : undefined,
    padding:
      padX > 0 || padY > 0
        ? `${rounded(padY)}px ${rounded(padX)}px`
        : undefined,
  };
}
