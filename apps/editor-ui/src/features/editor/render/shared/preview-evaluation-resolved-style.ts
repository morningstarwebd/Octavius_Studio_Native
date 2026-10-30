/**
 * render/shared/preview-evaluation-resolved-style.ts — semantic style extraction.
 *
 * Re-parses the evaluated CSS strings into renderer-neutral structures
 * (filters, shadows, strokes, text fill) so headless renderers never have to
 * parse CSS. Split from `preview-evaluation.ts` (plan §437).
 */

import type {
  EvaluatedTypography,
  PreviewEvaluation,
} from "./preview-evaluation-types";
import type {
  ResolvedFilter,
  ResolvedFill,
  ResolvedShadow,
  ResolvedStroke,
  ResolvedVisualStyle,
} from "./evaluated-scene";

export function parseCssFilters(filterString: string): ResolvedFilter[] {
  if (!filterString || filterString === "none") return [];
  const filters: ResolvedFilter[] = [];
  const regex = /(\w[\w-]*)\(([^)]+)\)/g;
  let match;
  while ((match = regex.exec(filterString)) !== null) {
    const kind = match[1];
    const valueStr = match[2].replace(/px|deg|%/g, "");
    const value = parseFloat(valueStr);
    if (!isNaN(value)) {
      filters.push({ kind, value });
    }
  }
  return filters;
}

export function parseTextShadows(shadowString: string): ResolvedShadow[] {
  if (!shadowString || shadowString === "none") return [];
  const shadows: ResolvedShadow[] = [];
  const parts = shadowString.split(/,(?![^(]*\))/);
  for (const part of parts) {
    const trimmed = part.trim();
    const match = trimmed.match(/(-?[\d.]+)px\s+(-?[\d.]+)px\s+(-?[\d.]+)px\s+(.+)/);
    if (match) {
      shadows.push({
        x: parseFloat(match[1]),
        y: parseFloat(match[2]),
        blur: parseFloat(match[3]),
        color: match[4].trim(),
      });
    }
  }
  return shadows;
}

export function parseTextStroke(strokeString: string): ResolvedStroke[] {
  if (!strokeString || strokeString === "none") return [];
  const match = strokeString.match(/([\d.]+)px\s+(.+)/);
  if (match) {
    return [{ color: match[2].trim(), width: parseFloat(match[1]) }];
  }
  return [];
}

export function buildResolvedRenderStyle(
  evaluation: PreviewEvaluation,
): ResolvedVisualStyle {
  const filters = parseCssFilters(evaluation.filter);
  const shadows = evaluation.typography
    ? parseTextShadows(evaluation.typography.textShadow)
    : [];
  const strokes = evaluation.typography
    ? parseTextStroke(evaluation.typography.WebkitTextStroke)
    : [];

  let fill: ResolvedFill | null = null;
  if (evaluation.typography) {
    const t: EvaluatedTypography = evaluation.typography;
    fill = {
      color: t.color,
      backgroundImage: t.backgroundImage ?? null,
      backgroundClip: t.backgroundClip ?? null,
      WebkitBackgroundClip: t.WebkitBackgroundClip ?? null,
      WebkitTextFillColor: t.WebkitTextFillColor ?? null,
      padding: t.padding ?? null,
      backgroundColor: t.backgroundColor ?? null,
      borderRadius: t.borderRadius ?? null,
      border: t.border ?? null,
    };
  }

  return { filters, shadows, strokes, fill };
}
