// Part 1 of the split module (mechanical; logic unchanged).
import type { ExportSnapshot } from "../../export/types";
import { SNAPSHOT_VERSION, CANONICAL_KEYFRAME_PROPERTIES, EFFECT_PARAM_KEY_PREFIX, MASK_TRACK_KEY_PREFIX } from "../../export/types";


// ─── Types ──────────────────────────────────────────────────────────────────

export interface StructuralError {
  readonly type:
    | "duplicate_id"
    | "missing_clip"
    | "missing_fps"
    | "missing_canvas"
    | "unsupported_clip_type"
    | "invalid_transition_reference"
    | "unknown_keyframe_property"
    | "version_mismatch"
    | "unmigrated_legacy_field"
    | "invalid_typography"
    | "invalid_mask"
    | "invalid_shape";
  readonly message: string;
  readonly clipId?: string;
  readonly transitionId?: string;
}

export interface SemanticWarning {
  readonly type:
    | "unsupported_effect"
    | "missing_font"
    | "missing_lut"
    | "unsupported_clip_type"
    | "unknown_transition_kind"
    | "invalid_effect_params"
    | "parameter_out_of_range"
    | "unknown_animation_kind"
    | "deferred_keyframe_property";
  readonly message: string;
  readonly clipId?: string;
  readonly transitionId?: string;
}

export interface ValidationResult {
  readonly structural: readonly StructuralError[];
  readonly semantic: readonly SemanticWarning[];
  readonly valid: boolean;
}

// ─── Unsupported clip types ─────────────────────────────────────────────────
//
// These clip types are explicit non-goals for the native export runtime. They
// must be detected at export time and surfaced to the user — never silently
// dropped (Architectural Principle #6/#7).

/** Clip types the native renderer cannot render and which must never be dropped. */
export const NON_RENDERABLE_CLIP_TYPES = new Set(["motion-graphic", "illustration", "overlay"]);

/** Clip types that are partially supported — render, but warn. */
export const PARTIAL_CLIP_TYPES = new Set(["adjustment"]);

// ─── Typography validation (Phase 6/7) ──────────────────────────────────────
//
// Mirrors the Rust validator in native-export-runtime/crates/snapshot/src/validate.rs.
// Validates the canonical typography data of text/caption clips so the native
// evaluator can assume the words/overrides are well-formed.

/** Animation kinds the editor can emit (Phase 7). Unknown kinds warn. */
export const KNOWN_ANIMATION_KINDS = new Set([
  "none", "fadeIn", "slideUp", "slideUpImpact", "scalePop", "bounce",
  "pulseGlow", "wordReveal", "karaoke", "typeIn", "ocx-typewriter",
  "staggeredLineReveal", "softFocus",
]);

/** Per-word override maps (parallel to details.words[]) keyed by word index. */
export const WORD_OVERRIDE_MAP_KEYS = [
  "wordColors", "wordOpacities", "wordSizes", "wordWeights",
  "wordFontFamilies", "wordBackgrounds",
];

/** Typography fields that must be finite numbers when present. */
export const TYPOGRAPHY_NUMERIC_FIELDS = [
  "fontSize", "letterSpacing", "lineHeight", "wordSpacing", "maxWidth",
];

/** Validate the canonical typography data of a text/caption clip (Phase 6/7). */
export function validateTypography(
  clip: ExportSnapshot["clips"][number],
  structural: StructuralError[],
  semantic: SemanticWarning[],
): void {
  const details = clip.details as Record<string, unknown>;

  if (typeof details.text !== "string") {
    semantic.push({
      type: "missing_font",
      message: `Clip "${clip.id}" (text/caption) has no string "text" in details`,
      clipId: clip.id,
    });
  }

  if (Array.isArray(details.words)) {
    (details.words as unknown[]).forEach((entry, i) => {
      const hasWord =
        typeof entry === "object" && entry !== null &&
        typeof (entry as Record<string, unknown>).word === "string";
      if (!hasWord) {
        structural.push({
          type: "invalid_typography",
          message: `Clip "${clip.id}" words[${i}] is missing a string "word" field`,
          clipId: clip.id,
        });
      }
    });
  }

  if (typeof details.animation === "string" && !KNOWN_ANIMATION_KINDS.has(details.animation)) {
    semantic.push({
      type: "unknown_animation_kind",
      message: `Clip "${clip.id}" has unknown animation kind "${details.animation}"`,
      clipId: clip.id,
    });
  }

  for (const key of WORD_OVERRIDE_MAP_KEYS) {
    const map = details[key];
    if (map && typeof map === "object" && !Array.isArray(map)) {
      for (const k of Object.keys(map)) {
        if (!/^\d+$/.test(k)) {
          structural.push({
            type: "invalid_typography",
            message: `Clip "${clip.id}" ${key} has non-integer key "${k}"`,
            clipId: clip.id,
          });
        }
      }
    }
  }

  for (const key of TYPOGRAPHY_NUMERIC_FIELDS) {
    const v = details[key];
    if (typeof v === "number" && !Number.isFinite(v)) {
      structural.push({
        type: "invalid_typography",
        message: `Clip "${clip.id}" ${key} is not a finite number`,
        clipId: clip.id,
      });
    }
  }
}

// ─── Mask validation (Phase 8) ───────────────────────────────────────────────
//
// Mirrors the Rust validator in
// native-export-runtime/crates/snapshot/src/validate.rs and the editor's
// engine-core.ts Mask model. Disabled masks are skipped (matching the preview
// `getMaskStyle` behaviour).

export const MASK_TYPE_NAMES = new Set(["oval", "ellipse", "rectangle", "rect", "custom", "polygon"]);

export function validateMasks(
  clip: ExportSnapshot["clips"][number],
  structural: StructuralError[],
  semantic: SemanticWarning[],
): void {
  const masks = (clip.details.masks as { masks?: unknown[] } | undefined)?.masks;
  if (!Array.isArray(masks)) return;

  masks.forEach((m, i) => {
    const mask = m as Record<string, unknown>;
    if (mask.enabled === false) return;
    const maskType = typeof mask.type === "string" ? mask.type : "";
    const label = `"${clip.id}" mask ${i} type='${maskType}'`;
    if (!MASK_TYPE_NAMES.has(maskType)) {
      structural.push({
        type: "invalid_mask",
        message: `Clip ${label} — unknown mask type`,
        clipId: clip.id,
      });
      return;
    }
    if (typeof mask.feather === "number" && mask.feather < 0) {
      semantic.push({
        type: "parameter_out_of_range",
        message: `Clip ${label} has negative feather ${mask.feather}`,
        clipId: clip.id,
      });
    }
    if (typeof mask.opacity === "number" && (mask.opacity < 0 || mask.opacity > 1)) {
      semantic.push({
        type: "parameter_out_of_range",
        message: `Clip ${label} has out-of-range opacity ${mask.opacity}`,
        clipId: clip.id,
      });
    }
    if (maskType === "custom" || maskType === "polygon") {
      const points = Array.isArray(mask.points) ? mask.points : [];
      if (points.length < 3) {
        structural.push({
          type: "invalid_mask",
          message: `Clip ${label} — custom/polygon mask needs >=3 points, got ${points.length}`,
          clipId: clip.id,
        });
      }
    }
  });
}

// ─── Shape validation (Phase 8) ──────────────────────────────────────────────
//
// Mirrors `player/items/shape.tsx` + `calculateContainerStyles`.

export function validateShape(
  clip: ExportSnapshot["clips"][number],
  structural: StructuralError[],
  semantic: SemanticWarning[],
): void {
  const details = clip.details;
  const color =
    (typeof details.backgroundColor === "string" && details.backgroundColor.length > 0
      ? details.backgroundColor
      : details.shapeFill) ?? "#808080";
  if (typeof color !== "string" || !/^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(color)) {
    structural.push({
      type: "invalid_shape",
      message: `Clip "${clip.id}" has non-canonical shape fill "${color}" — expected #RRGGBB or #RRGGBBAA`,
      clipId: clip.id,
    });
  }
  if (typeof details.borderRadius === "number" && (details.borderRadius < 0 || details.borderRadius > 100)) {
    semantic.push({
      type: "parameter_out_of_range",
      message: `Clip "${clip.id}" has out-of-range borderRadius ${details.borderRadius} (0..100)`,
      clipId: clip.id,
    });
  }
}

// ─── Canonical keyframe property names ──────────────────────────────────────
//
// The set of keyframe track names the snapshot writer emits (see
// snapshot-canonicalize.ts). Validation checks that every track in
// keyframesByClip is either a canonical name or follows the
// effect.{effectId}.{param} convention.

export const CANONICAL_KEYFRAME_NAMES = new Set<string>(Object.values(CANONICAL_KEYFRAME_PROPERTIES));

/**
 * Deferred keyframe track *names* (Phase 1A) — known, but not yet canonical.
 *
 * Exactly one name, and that is not an oversight. `volume` and `timeRemap`
 * already appear in `CANONICAL_KEYFRAME_PROPERTIES`, so they are canonical at
 * the *name* level. The original carve-out listed all three
 * (`name === "volume" || name === "playbackRate" || name === "timeRemap"`) but
 * ran *after* the canonical check, so two of its three branches were
 * unreachable: `volume`/`timeRemap` were already accepted as canonical, and
 * only `playbackRate` ever reached the carve-out. The ledger recorded the
 * three together (as does Rust's evaluator, which groups them for *value*
 * handling), which is how the dead branches stayed invisible.
 *
 * This set mirrors `DEFERRED_KEYFRAME_NAMES` in
 * `native-export-runtime/crates/snapshot/src/validate.rs` and is pinned to it by
 * `tests/snapshot-validator.test.ts`.
 *
 * Do NOT confuse it with `DEFERRED_PASSTHROUGH_PROPERTIES` in
 * `snapshot-canonicalize.ts`, which legitimately has three names. That one is a
 * *value* deferral — the writer passes those tracks through unscaled because
 * audio canonicalization is Phase 1A — and is deliberately a different set.
 * This one is a *name* deferral, which is all a validator can observe.
 *
 * Why warn instead of staying silent: F.4's decision was "close carve-out
 * (validate warns)". A track the writer emits but the validator cannot check
 * used to look identical to one the validator had checked and approved. It
 * stays out of `structural`, so `ValidationResult.valid` is unaffected and no
 * export that works today starts failing.
 *
 * Exported so the TS↔Rust parity pin can compare the two sets directly.
 */
export const DEFERRED_KEYFRAME_NAMES = new Set<string>(["playbackRate"]);

/** How a keyframe track name is judged. Five outcomes, deliberately distinct. */
export type KeyframeNameVerdict = "canonical" | "effect-param" | "mask-track" | "deferred" | "unknown";

/**
 * Classify a keyframe track name.
 *
 * `deferred` must stay distinguishable from both `canonical` and `unknown`:
 * collapsing it into either one is exactly how the carve-out became invisible in
 * the first place (as `canonical`, it was silently accepted; as `unknown`, it
 * would abort every export carrying a playbackRate keyframe).
 */
export function classifyKeyframeName(name: string): KeyframeNameVerdict {
  if (CANONICAL_KEYFRAME_NAMES.has(name)) return "canonical";
  if (name.startsWith(EFFECT_PARAM_KEY_PREFIX)) return "effect-param";
  if (name.startsWith(MASK_TRACK_KEY_PREFIX)) return "mask-track";
  if (DEFERRED_KEYFRAME_NAMES.has(name)) return "deferred";
  return "unknown";
}
