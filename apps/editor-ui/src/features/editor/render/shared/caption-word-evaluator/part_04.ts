// Part 4 of the split module (mechanical; logic unchanged).
import type { ResolvedCaptionWord } from "./part_02";
import { animationKindFor } from "./part_02";
import { withAlpha } from "./part_03";
import type { EvaluableClip } from "../evaluation-input";
import {
  parseColor,
  serializeCanonicalWord,
  type CanonicalAnimationMeta,
  type CanonicalAnimOutput,
  type CanonicalWord,
  type CanonicalWordInput,
} from "../canonical";


export function resolvedWordToCanonical(
  word: ResolvedCaptionWord,
  clip: EvaluableClip
): CanonicalWord {
  const details = clip.details as Record<string, unknown>;
  const animationKey = (details.animation as string) ?? "none";
  const animationDurationSec = ((details.animationDuration as number) ?? 200) / 1000;
  const perWordStaggerMs = (details.perWordStaggerMs as number) ?? 0;

  const anim = word.animationState;
  const kind = animationKindFor(animationKey);
  const progress = anim.progress;

  // Underline / strikethrough from textDecoration
  const textDecoration = (details.textDecoration as string) ?? "none";
  const underline = textDecoration.includes("underline");
  const strikethrough = textDecoration.includes("line-through");

  // Stroke: effects.stroke.layers[0] or borderWidth/borderColor
  let stroke: CanonicalWordInput["stroke"] = undefined;
  const effects = details.effects as Record<string, unknown> | undefined;
  const strokeObj = effects?.stroke as Record<string, unknown> | undefined;
  if (strokeObj?.enabled) {
    const layers = strokeObj.layers as Array<Record<string, unknown>> | undefined;
    const layer0 = layers?.[0];
    if (layer0) {
      stroke = {
        width: (layer0.width as number) ?? 1,
        color: withAlpha(
          parseColor((layer0.color as string) ?? "#000000"),
          (layer0.opacity as number) ?? 1,
        ),
      };
    }
  }
  if (!stroke) {
    const bw = (details.borderWidth as number) ?? 0;
    if (bw > 0) {
      stroke = {
        width: bw,
        color: parseColor((details.borderColor as string) ?? "#000000"),
      };
    }
  }

  // Shadow — boxShadow2 (modern caption box control) then legacy boxShadow.
  let shadow: CanonicalWordInput["shadow"] = undefined;
  const boxShadow2 = details.boxShadow2 as Record<string, unknown> | undefined;
  if (boxShadow2?.enabled) {
    shadow = {
      x: (boxShadow2.x as number) ?? 0,
      y: (boxShadow2.y as number) ?? 0,
      blur: (boxShadow2.blur as number) ?? 0,
      color: withAlpha(
        parseColor((boxShadow2.color as string) ?? "#000000"),
        (boxShadow2.opacity as number) ?? 1,
      ),
    };
  }
  if (!shadow) {
    const boxShadow = details.boxShadow as Record<string, unknown> | undefined;
    if (boxShadow) {
      shadow = {
        x: (boxShadow.x as number) ?? 0,
        y: (boxShadow.y as number) ?? 0,
        blur: (boxShadow.blur as number) ?? 0,
        color: parseColor((boxShadow.color as string) ?? "#000000"),
      };
    }
  }

  // Glow: details.glow {enabled,color,blur,opacity} or effects.glow.layers[0]
  let glow: CanonicalWordInput["glow"] = undefined;
  const glowObj = details.glow as Record<string, unknown> | undefined;
  if (glowObj?.enabled) {
    glow = {
      amount: (glowObj.opacity as number) ?? 1,
      radius: (glowObj.blur as number) ?? 18,
      color: parseColor((glowObj.color as string) ?? "#c4b5fd"),
    };
  }
  if (!glow && effects?.glow) {
    const glowEffect = effects.glow as Record<string, unknown>;
    if (glowEffect.enabled) {
      const layers = glowEffect.layers as Array<Record<string, unknown>> | undefined;
      const layer0 = layers?.[0];
      if (layer0) {
        glow = {
          amount: (layer0.opacity as number) ?? 1,
          radius: (layer0.blur as number) ?? 18,
          color: parseColor((layer0.color as string) ?? "#ffffff"),
        };
      }
    }
  }

  // Fill gradient: details.textGradient {enabled,angle,colorA,colorB}
  let fillGradient: CanonicalWordInput["fillGradient"] = undefined;
  const tg = details.textGradient as Record<string, unknown> | undefined;
  if (tg?.enabled) {
    const stopsArr = tg.stops as
      | Array<Record<string, unknown>>
      | undefined;
    const stops = stopsArr && stopsArr.length > 0
      ? stopsArr.map((s) => ({
          position: (s.position as number) ?? 0,
          color: parseColor((s.color as string) ?? "#ffffff"),
        }))
      : [
          { position: 0, color: parseColor((tg.colorA as string) ?? "#ffffff") },
          { position: 1, color: parseColor((tg.colorB as string) ?? "#c4b5fd") },
        ];
    fillGradient = {
      angle: (tg.angle as number) ?? 90,
      stops,
    };
  }

  // Box background gradient: per-word wordBoxes/wordBackgrounds entry wins,
  // else clip-level boxGradient* keys (mirror of Rust resolve_word_box).
  let backgroundGradient: CanonicalWordInput["backgroundGradient"] = undefined;
  const boxGradientType = details.boxGradientType as string | undefined;
  if (boxGradientType) {
    backgroundGradient = {
      angle: (details.boxGradientAngle as number) ?? 90,
      stops: [
        { position: 0, color: parseColor((details.boxGradientColorA as string) ?? "#000000") },
        { position: 1, color: parseColor((details.boxGradientColorB as string) ?? "#000000") },
      ],
    };
  }

  // Box background — modern box* keys (feature-registry mapping:
    // boxColor→backgroundColor, boxOpacity→backgroundOpacity,
    // boxRadius→borderRadius, boxPaddingX/Y→padding, boxBorder*→border,
    // boxShadow2→shadow). A per-word wordBoxes/wordBackgrounds entry wins
    // (Preview word highlight). Matches Rust resolve_word_box + the DOM
    // container (caption-word-renderer.tsx containerStyle).
    const boxEnabled = details.boxBackgroundEnabled === true;
    const boxOverrides = (details.wordBoxes ?? details.wordBackgrounds) as
      | Record<string, Record<string, unknown>>
      | undefined;
    const wo = boxOverrides?.[String(word.index)];
    const boxColorRaw =
      (wo?.color as string | undefined) ??
      (boxEnabled ? ((details.boxColor as string) ?? "transparent") : undefined) ??
      ((details.backgroundColor as string) ?? undefined);
    const boxBackgroundOn =
      !!boxColorRaw &&
      boxColorRaw !== "transparent" &&
      (boxEnabled || wo !== undefined);
    const boxBackgroundColor = boxBackgroundOn ? boxColorRaw : undefined;
    const boxBackgroundOpacity =
      (wo?.opacity as number | undefined) ??
      (details.boxOpacity as number | undefined) ??
      (details.backgroundOpacity as number | undefined) ??
      undefined;
    const boxRadiusVal =
      (wo?.radius as number | undefined) ??
      (details.boxRadius as number | undefined) ??
      (details.borderRadius as number | undefined) ??
      undefined;
    const boxPadVal =
      (wo?.padding as number | undefined) ??
      (details.boxPaddingX as number | undefined) ??
      (details.boxPaddingY as number | undefined) ??
      (details.padding as number | undefined) ??
      (details.containerPaddingX as number | undefined) ??
      (details.containerPaddingY as number | undefined);
    const boxBorderWidth =
      (wo?.borderWidth as number | undefined) ??
      (details.boxBorderWidth as number | undefined);
    const boxBorderColor =
      (wo?.borderColor as string | undefined) ??
      (details.boxBorderColor as string | undefined) ??
      "#ffffff";

    const input: CanonicalWordInput = {
    index: word.index,
    text: word.text,
    startMs: word.startMs,
    endMs: word.endMs,
    x: word.x,
    y: word.y,
    width: word.width,
    height: word.height,
    lineIndex: word.lineIndex,
    positionInLine: word.positionInLine,
    lineWordCount: word.lineWordCount,
    fontFamily: word.fontFamily,
    fontSize: word.fontSize,
    fontWeight: word.fontWeight,
    fontStyle: word.fontStyle as CanonicalWordInput["fontStyle"],
    letterSpacing: word.letterSpacing,
    lineHeight: word.lineHeight,
    wordSpacing: word.wordSpacing,
    textAlign: word.textAlign,
    underline,
    strikethrough,
    fillColor: word.fillColor,
    fillGradient,
    backgroundGradient,
    stroke,
    shadow,
    glow,
    backgroundColor: boxBackgroundColor,
    backgroundOpacity: boxBackgroundOpacity,
    borderRadius: boxRadiusVal,
    padding: boxPadVal,
    border:
      boxBorderWidth && boxBorderWidth > 0
        ? { width: boxBorderWidth, color: parseColor(boxBorderColor ?? "#ffffff") }
        : undefined,
    isActive: word.isActive,
    isAppeared: word.isAppeared,
    isKeyword: word.isKeyword,
    isPower: word.isPower,
    opacity: word.opacity,
    rotationDeg: 0,
    scale: anim.scale,
    offsetX: anim.translateX,
    offsetY: anim.translateY,
    skewXDeg: 0,
    skewYDeg: 0,
    anchorX: 0.5,
    anchorY: 0.5,
    blur: anim.blur,
    animation:
      kind === "none"
        ? null
        : {
            kind,
            name: animationKey === "none" ? null : animationKey,
            phase: anim.isActive ? "in" : "loop",
            progress,
            easing: "ease-out",
            delayMs: perWordStaggerMs * word.index,
            durationMs: animationDurationSec * 1000,
            order: word.positionInLine,
          },
    animOutput: {
      opacity: anim.opacity,
      offsetX: anim.translateX,
      offsetY: anim.translateY,
      scale: anim.scale,
      rotationDeg: 0,
      blur: anim.blur,
    } satisfies CanonicalAnimOutput,
  };

  return serializeCanonicalWord(input);
}
