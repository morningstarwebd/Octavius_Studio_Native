/**
 * Canonical parity utilities shared between golden writer and parity gate.
 * Loads fixtures, builds EvaluableClip, runs evaluator, serializes canonical.
 */

import * as fs from "node:fs";
import * as path from "node:path";
import {
  evaluateCaptionWordAtTime,
  resolvedWordToCanonical,
} from "../../src/features/editor/render/shared/caption-word-evaluator";
import type { EvaluableClip } from "../../src/features/editor/render/shared/evaluation-input";
import {
  parseColor,
  serializeCanonicalTypography,
  serializeCanonicalLayout,
  serializeCanonicalTextFrame,
} from "../../src/features/editor/render/shared/canonical";
import type { CanonicalTypographyInput } from "../../src/features/editor/render/shared/canonical";

// ─── Fixture types ─────────────────────────────────────────────────────────

interface FixtureClip {
  id: string;
  name: string;
  clip_type: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  details: Record<string, unknown>;
}

export interface Fixture {
  name: string;
  layer: string;
  description: string;
  fps: number;
  canvasWidth: number;
  canvasHeight: number;
  samples: number[];
  clip: FixtureClip;
}

// ─── Path helpers ──────────────────────────────────────────────────────────

const REPO_ROOT = path.resolve(__dirname, "../../../..");
export const FIXTURES_DIR = path.join(REPO_ROOT, "specs/canonical-text-schema/fixtures");
export const GOLDENS_DIR = path.join(REPO_ROOT, "specs/canonical-text-schema/goldens");

export function loadFixture(relPath: string): Fixture {
  const full = path.join(FIXTURES_DIR, relPath);
  return JSON.parse(fs.readFileSync(full, "utf-8")) as Fixture;
}

export function loadGolden(relPath: string): Record<string, unknown> | null {
  const full = path.join(GOLDENS_DIR, relPath);
  if (!fs.existsSync(full)) return null;
  return JSON.parse(fs.readFileSync(full, "utf-8")) as Record<string, unknown>;
}

export function writeGolden(relPath: string, data: unknown): void {
  const full = path.join(GOLDENS_DIR, relPath);
  const dir = path.dirname(full);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(full, JSON.stringify(data, null, 2) + "\n", "utf-8");
}

export function fixtureGoldenPath(fixture: Fixture): string {
  return `${fixture.layer}/${fixture.name}.json`;
}

// ─── EvaluableClip builder ────────────────────────────────────────────────

export function buildEvaluableClip(fixture: Fixture): EvaluableClip {
  const c = fixture.clip;
  return {
    id: c.id,
    type: c.clip_type === "caption" ? "caption" : "text",
    trackId: "t0",
    display: c.display,
    trim: c.trim,
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1,
      rotate: 0, opacity: 1,
      flipX: false, flipY: false,
      anchorX: 0.5, anchorY: 0.5,
    },
    details: c.details,
    appliedEffects: [],
  };
}

// ─── Canonical typography from details ─────────────────────────────────────
// Mirrors the Rust parse_typography_style + canonical build exactly.

function withAlpha(
  color: { r: number; g: number; b: number; a: number },
  opacity: number,
): { r: number; g: number; b: number; a: number } {
  if (opacity >= 1) return color;
  const clamped = Math.max(0, Math.min(1, opacity));
  return { r: color.r, g: color.g, b: color.b, a: Math.round(color.a * clamped) };
}

export function typographyInputFromDetails(
  details: Record<string, unknown>,
  canvasWidth: number,
): CanonicalTypographyInput {
  const fontFamily = (details.fontFamily as string) || "Inter";
  const fontSize = (details.fontSize as number) ?? 32;
  const fontWeight = (details.fontWeight as number) ?? 400;
  const fontStyle = (details.fontStyle as string) ?? "normal";
  const letterSpacing = parseFloat(String(details.letterSpacing ?? 0)) || 0;
  const wordSpacing = (details.wordSpacing as number) ?? 0;
  const textAlign = (details.textAlign as string) ?? "center";
  const writingMode = (details.writingMode as string) ?? "horizontal-tb";
  const textTransform = (details.textTransform as string) ?? "none";
  const wordBreak = (details.wordBreak as string) ?? "normal";
  const maxWidth = (details.maxWidth as number) ?? canvasWidth * 0.8;
  const textDecoration = (details.textDecoration as string) ?? "none";
  const underline = textDecoration.includes("underline");
  const strikethrough = textDecoration.includes("line-through");

  // Shadow: details.boxShadow {x,y,blur,color}
  const boxShadow = details.boxShadow as Record<string, unknown> | undefined;

  // Stroke: effects.stroke.layers[0] or borderWidth/borderColor
  let stroke = null;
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

  // Glow: details.glow {enabled,color,blur,opacity} or effects.glow.layers[0]
  let glow = null;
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

  // Text gradient: details.textGradient {enabled,angle,colorA,colorB} or
  // multi-stop {enabled,type,angle,stops:[{position,color}]}
  let textGradient = null;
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
    textGradient = {
      angle: (tg.angle as number) ?? 90,
      stops,
    };
  }

  // Box background gradient: details.boxGradientType + colors + angle
  let backgroundGradient = null;
  if (details.boxGradientType) {
    backgroundGradient = {
      angle: (details.boxGradientAngle as number) ?? 90,
      stops: [
        { position: 0, color: parseColor((details.boxGradientColorA as string) ?? "#000000") },
        { position: 1, color: parseColor((details.boxGradientColorB as string) ?? "#000000") },
      ],
    };
  }

  // Canonical line height mirrors Rust typography_to_canonical: finite css
  // <= 10 is a multiplier (fontSize * css); > 10 is absolute px; missing/NAN
  // falls back to fontSize * 1.2.
  const rawLineHeight = details.lineHeight as number | undefined;
  const lineHeight =
    rawLineHeight !== undefined && Number.isFinite(rawLineHeight)
      ? rawLineHeight <= 10
        ? fontSize * rawLineHeight
        : rawLineHeight
      : fontSize * 1.2;

  return {
    fontFamily,
    fontSize,
    fontWeight: fontWeight as CanonicalTypographyInput["fontWeight"],
    fontStyle: fontStyle as CanonicalTypographyInput["fontStyle"],
    letterSpacing,
    lineHeight,
    wordSpacing,
    textAlign: textAlign as CanonicalTypographyInput["textAlign"],
    writingMode: writingMode as CanonicalTypographyInput["writingMode"],
    textTransform: textTransform as CanonicalTypographyInput["textTransform"],
    wordBreak: wordBreak as CanonicalTypographyInput["wordBreak"],
    maxWidth,
    color: (details.color as string) ?? "#ffffff",
    underline,
    strikethrough,
    backgroundColor: (details.backgroundColor as string) ?? null,
    backgroundOpacity: (details.backgroundOpacity as number) ?? 0,
    borderRadius: (details.borderRadius as number) ?? 0,
    // Padding mirrors Rust: details.padding, else containerPaddingX/Y (the
    // legacy flat-padding keys the preview/renderer ship).
    padding:
      (details.padding as number) ??
      (details.containerPaddingX as number) ??
      (details.containerPaddingY as number) ??
      0,
    border: null,
    boxShadow: boxShadow ? {
      x: (boxShadow.x as number) ?? 0,
      y: (boxShadow.y as number) ?? 0,
      blur: (boxShadow.blur as number) ?? 0,
      color: parseColor((boxShadow.color as string) ?? "#000000"),
    } : null,
    stroke,
    glow,
    textGradient,
    backgroundGradient,
  };
}

// ─── Full canonical frame for one sample ───────────────────────────────────

export function buildCanonicalFrame(
  fixture: Fixture,
  timeMs: number,
): { frame: number; canonicalFrame: ReturnType<typeof serializeCanonicalTextFrame> } | null {
  const evalClip = buildEvaluableClip(fixture);
  const wordEval = evaluateCaptionWordAtTime(
    evalClip, timeMs, fixture.fps, fixture.canvasWidth, fixture.canvasHeight,
  );
  if (!wordEval || wordEval.words.length === 0) return null;

  const canonicalWords = wordEval.words.map((w) => resolvedWordToCanonical(w, evalClip));
  const typoInput = typographyInputFromDetails(fixture.clip.details, fixture.canvasWidth);
  const canonicalTypography = serializeCanonicalTypography(typoInput);
  const canonicalLayout = serializeCanonicalLayout(wordEval.layout);
  const canonicalFrame = serializeCanonicalTextFrame(canonicalTypography, canonicalWords, canonicalLayout);
  const frame = Math.round((timeMs / 1000) * fixture.fps);

  return { frame, canonicalFrame };
}

// ─── Build full golden for a fixture ───────────────────────────────────────

export interface GoldenSample {
  frame: number;
  timeMs: number;
  canonicalFrame: ReturnType<typeof serializeCanonicalTextFrame>;
}

export interface GoldenFile {
  schemaVersion: { schemaMajor: number; schemaMinor: number; schemaPatch: number };
  fixture: string;
  fps: number;
  canvasWidth: number;
  canvasHeight: number;
  samples: GoldenSample[];
}

export function buildGolden(fixture: Fixture): GoldenFile {
  const samples: GoldenSample[] = [];
  for (const timeMs of fixture.samples) {
    const result = buildCanonicalFrame(fixture, timeMs);
    if (result) {
      samples.push({ frame: result.frame, timeMs, canonicalFrame: result.canonicalFrame });
    }
  }
  return {
    schemaVersion: { schemaMajor: 1, schemaMinor: 0, schemaPatch: 0 },
    fixture: `${fixture.layer}/${fixture.name}`,
    fps: fixture.fps,
    canvasWidth: fixture.canvasWidth,
    canvasHeight: fixture.canvasHeight,
    samples,
  };
}

// ─── Tolerant deep-equal for JSON comparison ───────────────────────────────

export function deepEqualTolerant(
  a: unknown, b: unknown,
  path = "",
  errors: string[] = [],
): boolean {
  if (a === b) return true;

  // Numbers: tolerance 1e-6
  if (typeof a === "number" && typeof b === "number") {
    if (Math.abs(a - b) <= 1e-6) return true;
    // Handle 0 vs 0.0 (same in JS)
    if (a === 0 && b === 0) return true;
    errors.push(`${path}: ${a} !== ${b}`);
    return false;
  }

  // Null/undefined
  if (a == null && b == null) return true;
  if (a == null || b == null) {
    errors.push(`${path}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);
    return false;
  }

  // Strings
  if (typeof a === "string" && typeof b === "string") {
    if (a === b) return true;
    errors.push(`${path}: "${a}" !== "${b}"`);
    return false;
  }

  // Booleans
  if (typeof a === "boolean" && typeof b === "boolean") {
    if (a === b) return true;
    errors.push(`${path}: ${a} !== ${b}`);
    return false;
  }

  // Arrays
  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) {
      errors.push(`${path}: array length ${a.length} !== ${b.length}`);
      return false;
    }
    let ok = true;
    for (let i = 0; i < a.length; i++) {
      if (!deepEqualTolerant(a[i], b[i], `${path}[${i}]`, errors)) ok = false;
    }
    return ok;
  }

  // Objects
  if (typeof a === "object" && typeof b === "object") {
    const keysA = Object.keys(a as Record<string, unknown>).sort();
    const keysB = Object.keys(b as Record<string, unknown>).sort();
    if (keysA.length !== keysB.length) {
      errors.push(`${path}: object keys ${keysA.length} !== ${keysB.length}`);
      return false;
    }
    let ok = true;
    for (let i = 0; i < keysA.length; i++) {
      if (keysA[i] !== keysB[i]) {
        errors.push(`${path}: key "${keysA[i]}" !== "${keysB[i]}"`);
        return false;
      }
    }
    for (const key of keysA) {
      if (!deepEqualTolerant(
        (a as Record<string, unknown>)[key],
        (b as Record<string, unknown>)[key],
        `${path}.${key}`,
        errors,
      )) ok = false;
    }
    return ok;
  }

  errors.push(`${path}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);
  return false;
}
