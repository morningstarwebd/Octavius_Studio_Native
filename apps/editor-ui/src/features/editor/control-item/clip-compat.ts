/**
 * control-item/clip-compat.ts — NEW FILE
 *
 * Centralized compatibility shim for converting engine Clip to legacy shapes
 * that un-migrated child components still expect.
 */

import type { Clip } from "../engine/engine-core";

export interface TrackItemCompat {
  id: string;
  type: string;
  name: string;
  display: { from: number; to: number };
  trim:    { from: number; to: number };
  details: Record<string, unknown>;
}

export interface TextPropertiesCompat {
  color:              string;
  colorDisplay:       string;
  backgroundColor:    string;
  fontSize:           number;
  fontSizeDisplay:    string;
  fontFamily:         string;
  fontFamilyDisplay:  string;
  opacity:            number;
  opacityDisplay:     string;
  textAlign:          string;
  textDecoration:     string;
  borderWidth:        number;
  borderColor:        string;
  boxShadow:          unknown;
}

export interface CaptionPropertiesCompat extends TextPropertiesCompat {
  appearedColor:         string;
  activeColor:           string;
  activeFillColor:       string;
  isKeywordColor:        string;
  preservedColorKeyWord: boolean;
}

export function clipToTrackItemCompat(clip: Clip): TrackItemCompat {
  const d = clip.details as Record<string, unknown>;
  return {
    id:      clip.id,
    type:    clip.type,
    name:    clip.name,
    display: clip.display,
    trim:    clip.trim,
    details: {
      ...d,
      opacity: clip.transform.opacity,
      rotate:  clip.transform.rotate,
      left:    clip.transform.x,
      top:     clip.transform.y,
      scaleX:  clip.transform.scaleX,
      scaleY:  clip.transform.scaleY,
      flipX:   clip.transform.flipX,
      flipY:   clip.transform.flipY,
      // Include applied effects so player can render them
      appliedEffects: clip.appliedEffects || [],
    },
  };
}

// ---------------------------------------------------------------------------
// TXT-002 canonical property authority for the horizontal-bar text/caption
// editors. Canonical shapes (the ones the dock panels and both renderers
// own) are:
//   background -> boxBackgroundEnabled / boxColor / boxOpacity (+ box* model)
//   stroke     -> effects.stroke  { enabled, layers[{color,width,opacity}] }
//   shadow     -> effects.shadow  { enabled, layers[{x,y,blur,color,opacity}] }
//   animation  -> animations { in:{name}, out, loop } + animDurationMs
// Legacy flat keys (backgroundColor, borderWidth/borderColor, boxShadow,
// animation/animationDuration) are READ here only as a fallback for clips
// saved before consolidation, and WRITTEN only as neutralisers
// ("transparent"/0/undefined) that retire the stale legacy carrier — the
// same pattern the preset pickers already use. Readers in the Rust engine
// keep their legacy fallbacks untouched, so old projects render identically.
// ---------------------------------------------------------------------------

type Details = Record<string, any>;

interface StrokeStyle { width: number; color: string; opacity: number }
interface ShadowStyle { color: string; x: number; y: number; blur: number; opacity: number }

function readStroke(d: Details): StrokeStyle {
  const fx = d.effects?.stroke;
  if (fx && typeof fx === "object") {
    // TXT-032D (approved D3): single-value reads surface the first
    // ELIGIBLE layer (per-layer enabled:false skipped), aligning with the
    // dock/player resolvers. No eligible layer -> no stroke values.
    const layer = Array.isArray(fx.layers)
      ? fx.layers.find((l: any) => l && l.enabled !== false)
      : undefined;
    if (fx.enabled === true && layer) {
      return {
        width: typeof layer.width === "number" ? layer.width : 0,
        color: typeof layer.color === "string" ? layer.color : "#000000",
        opacity: typeof layer.opacity === "number" ? layer.opacity : 1,
      };
    }
    return { width: 0, color: "#000000", opacity: 1 };
  }
  // Legacy fallback (pre-consolidation clips).
  return {
    width: (d.borderWidth as number) || 0,
    color: (d.borderColor as string) || "#000000",
    opacity: 1,
  };
}

function readShadow(d: Details): ShadowStyle {
  const fx = d.effects?.shadow;
  if (fx && typeof fx === "object") {
    const layer = Array.isArray(fx.layers) ? fx.layers[0] : undefined;
    if (fx.enabled === true && layer) {
      return {
        color: typeof layer.color === "string" ? layer.color : "#000000",
        x: typeof layer.x === "number" ? layer.x : 0,
        y: typeof layer.y === "number" ? layer.y : 0,
        blur: typeof layer.blur === "number" ? layer.blur : 0,
        opacity: typeof layer.opacity === "number" ? layer.opacity : 1,
      };
    }
    return { color: "#000000", x: 0, y: 0, blur: 0, opacity: 1 };
  }
  const legacy = (d.boxShadow as { color?: string; x?: number; y?: number; blur?: number }) || {};
  return {
    color: legacy.color || "#000000",
    x: legacy.x || 0,
    y: legacy.y || 0,
    blur: legacy.blur || 0,
    opacity: 1,
  };
}

/**
 * Current effects with legacy singles converted up into layered form when
 * the canonical kind is absent, so a canonical patch for one effect kind
 * never silently drops another kind still carried only by a legacy key.
 */
function canonicalEffectsFromDetails(d: Details): Record<string, any> {
  const current: Record<string, any> = { ...((d.effects as Record<string, any>) ?? {}) };
  if (!current.stroke) {
    const s = readStroke(d);
    current.stroke = s.width > 0
      ? { enabled: true, layers: [{ color: s.color, width: s.width, opacity: s.opacity }] }
      : { enabled: false, layers: [] };
  }
  if (!current.shadow) {
    const s = readShadow(d);
    const active = s.x !== 0 || s.y !== 0 || s.blur !== 0;
    current.shadow = active
      ? { enabled: true, layers: [{ x: s.x, y: s.y, blur: s.blur, color: s.color, opacity: s.opacity }] }
      : { enabled: false, layers: [] };
  }
  return current;
}

/** Canonical background patch for the horizontal-bar background control. */
export function textBackgroundPatch(d: Details, color: string): Record<string, unknown> {
  const hasBg = color !== "" && color !== "transparent";
  return {
    boxBackgroundEnabled: hasBg,
    boxColor: hasBg ? color : "transparent",
    // TXT-007: default 0.8 matches the Background panel enable-value, the
    // Rust builder default and the TXT-003 preview defaults. An explicit
    // existing boxOpacity is preserved verbatim.
    boxOpacity: typeof d.boxOpacity === "number" ? d.boxOpacity : 0.8,
    // Neutralise the legacy container-fill carrier.
    backgroundColor: "transparent",
  };
}

/**
 * TXT-019 (N1): deep-enough copy of an existing layers array so a bar
 * patch can edit layers[0] (the layer the bar displays) without mutating
 * the caller's details and without dropping layers[1..]. Returns null
 * when the kind carries no usable layers array (absent kind, legacy-only
 * clip, or shorthand shape) — those paths keep pre-TXT-019 behaviour.
 */
function copiedLayers(kind: any): any[] | null {
  if (kind && Array.isArray(kind.layers) && kind.layers.length > 0) {
    return kind.layers.map((l: any) => (l && typeof l === "object" ? { ...l } : l));
  }
  return null;
}

/** Canonical stroke patch; pass width and/or color, the other is preserved. */
export function textStrokePatch(
  d: Details,
  change: { width?: number; color?: string },
): Record<string, unknown> {
  const cur = readStroke(d);
  const width = change.width ?? cur.width;
  const color = change.color ?? cur.color;
  const effects = canonicalEffectsFromDetails(d);
  // TXT-019 (N1): preserve every pre-existing layer. The bar edits the
  // displayed first layer; all other layers (incl. disabled ones and
  // unknown fields) survive verbatim. Disabling the kind (width 0)
  // retains the layers so re-enabling loses nothing.
  const existing = copiedLayers(d.effects?.stroke);
  if (existing) {
    // TXT-032D (D3): the bar edits the DISPLAYED (first eligible) layer;
    // disabled layers and all other layers survive verbatim (TXT-019).
    // Fallback to index 0 when no layer is eligible (all-disabled case).
    const editIdxRaw = existing.findIndex((l: any) => l?.enabled !== false);
    const editIdx = editIdxRaw >= 0 ? editIdxRaw : 0;
    const first = { ...(existing[editIdx] && typeof existing[editIdx] === "object" ? existing[editIdx] : {}) };
    first.width = width;
    first.color = color;
    if (typeof first.opacity !== "number") first.opacity = cur.opacity;
    existing[editIdx] = first;
    effects.stroke = { ...d.effects.stroke, enabled: width > 0, layers: existing };
  } else {
    effects.stroke = width > 0
      ? { enabled: true, layers: [{ color, width, opacity: cur.opacity }] }
      : { enabled: false, layers: [] };
  }
  return {
    effects,
    // Neutralise legacy stroke carriers so they cannot double-apply.
    borderWidth: 0,
    borderColor: "transparent",
  };
}

/** Canonical glyph-shadow patch from the horizontal-bar shadow control. */
export function textShadowPatch(
  d: Details,
  shadow: { color: string; x: number; y: number; blur: number },
): Record<string, unknown> {
  const cur = readShadow(d);
  const active = shadow.x !== 0 || shadow.y !== 0 || shadow.blur !== 0;
  const effects = canonicalEffectsFromDetails(d);
  // TXT-019 (N1): same preservation rule as stroke — edit a copy of the
  // displayed first layer, retain every other layer verbatim, and keep
  // the layers when the kind is switched off.
  const existing = copiedLayers(d.effects?.shadow);
  if (existing) {
    const first = { ...(existing[0] && typeof existing[0] === "object" ? existing[0] : {}) };
    first.x = shadow.x;
    first.y = shadow.y;
    first.blur = shadow.blur;
    first.color = shadow.color;
    if (typeof first.opacity !== "number") first.opacity = cur.opacity;
    existing[0] = first;
    effects.shadow = { ...d.effects.shadow, enabled: active, layers: existing };
  } else {
    effects.shadow = active
      ? {
          enabled: true,
          layers: [{ x: shadow.x, y: shadow.y, blur: shadow.blur, color: shadow.color, opacity: cur.opacity }],
        }
      : { enabled: false, layers: [] };
  }
  return {
    effects,
    // Neutralise the legacy carrier (a BOX shadow natively, glyph shadow
    // only in the old preview scaling) so it cannot double-apply.
    boxShadow: undefined,
  };
}

export function clipToTextProperties(clip: Clip, fontFamily: string): TextPropertiesCompat {
  const d = clip.details as Record<string, unknown>;
  const opacity = clip.transform.opacity;
  const stroke = readStroke(d);
  const shadow = readShadow(d);
  const boxBg =
    d.boxBackgroundEnabled === true &&
    typeof d.boxColor === "string" &&
    d.boxColor !== "transparent"
      ? (d.boxColor as string)
      : null;
  return {
    color:             (d.color            as string)  || "#ffffff",
    colorDisplay:      (d.color            as string)  || "#ffffff",
    // Canonical box background first; legacy backgroundColor only for
    // clips saved before consolidation.
    backgroundColor:   boxBg ?? ((d.backgroundColor as string) || "transparent"),
    fontSize:          (d.fontSize         as number)  || 62,
    fontSizeDisplay:   `${(d.fontSize      as number)  || 62}px`,
    fontFamily,
    fontFamilyDisplay: fontFamily,
    opacity,
    opacityDisplay:    `${Math.round(opacity * 100)}%`,
    textAlign:         (d.textAlign        as string)  || "left",
    textDecoration:    (d.textDecoration   as string)  || "none",
    borderWidth:       stroke.width,
    borderColor:       stroke.color,
    boxShadow:         { color: shadow.color, x: shadow.x, y: shadow.y, blur: shadow.blur },
  };
}

export function clipToCaptionProperties(
  clip: Clip,
  fontFamily: string
): CaptionPropertiesCompat {
  const d = clip.details as Record<string, unknown>;
  return {
    ...clipToTextProperties(clip, fontFamily),
    appearedColor:         (d.appearedColor         as string)  || "#ffffff",
    activeColor:           (d.activeColor           as string)  || "#ffffff",
    activeFillColor:       (d.activeFillColor       as string)  || "#ffffff",
    isKeywordColor:        (d.isKeywordColor        as string)  || "transparent",
    preservedColorKeyWord: (d.preservedColorKeyWord as boolean) || false,
  };
}
