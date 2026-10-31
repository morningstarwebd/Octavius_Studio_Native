/**
 * render/shared/snapshot-validator.ts — Snapshot validation
 *
 * The permanent architectural stage between snapshot creation and evaluation
 * (Phase 1.5). Validates internal consistency — never modifies rendering
 * behavior, only validates and reports, so evaluation can assume "the
 * snapshot is internally consistent."
 *
 * Two levels: Structural (abort) and Semantic (warn).
 * Invalid snapshots should not render.
 */

import type { ExportSnapshot } from "../export/types";
import { SNAPSHOT_VERSION, CANONICAL_KEYFRAME_PROPERTIES, EFFECT_PARAM_KEY_PREFIX, MASK_TRACK_KEY_PREFIX } from "../export/types";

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
const NON_RENDERABLE_CLIP_TYPES = new Set(["motion-graphic", "illustration", "overlay"]);

/** Clip types that are partially supported — render, but warn. */
const PARTIAL_CLIP_TYPES = new Set(["adjustment"]);

// ─── Typography validation (Phase 6/7) ──────────────────────────────────────
//
// Mirrors the Rust validator in native-export-runtime/crates/snapshot/src/validate.rs.
// Validates the canonical typography data of text/caption clips so the native
// evaluator can assume the words/overrides are well-formed.

/** Animation kinds the editor can emit (Phase 7). Unknown kinds warn. */
const KNOWN_ANIMATION_KINDS = new Set([
  "none", "fadeIn", "slideUp", "slideUpImpact", "scalePop", "bounce",
  "pulseGlow", "wordReveal", "karaoke", "typeIn", "typewriter",
  "staggeredLineReveal",
]);

/** Per-word override maps (parallel to details.words[]) keyed by word index. */
const WORD_OVERRIDE_MAP_KEYS = [
  "wordColors", "wordOpacities", "wordSizes", "wordWeights",
  "wordFontFamilies", "wordBackgrounds",
];

/** Typography fields that must be finite numbers when present. */
const TYPOGRAPHY_NUMERIC_FIELDS = [
  "fontSize", "letterSpacing", "lineHeight", "wordSpacing", "maxWidth",
];

/** Validate the canonical typography data of a text/caption clip (Phase 6/7). */
function validateTypography(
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

const MASK_TYPE_NAMES = new Set(["oval", "ellipse", "rectangle", "rect", "custom", "polygon"]);

function validateMasks(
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

function validateShape(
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

const CANONICAL_KEYFRAME_NAMES = new Set<string>(Object.values(CANONICAL_KEYFRAME_PROPERTIES));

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

// ─── Validation ─────────────────────────────────────────────────────────────

export function validateSnapshot(snapshot: ExportSnapshot): ValidationResult {
  const structural: StructuralError[] = [];
  const semantic: SemanticWarning[] = [];

  // ── Version compatibility ──────────────────────────────────────────────
  if (snapshot.version !== SNAPSHOT_VERSION) {
    structural.push({
      type: "version_mismatch",
      message: `Snapshot version ${snapshot.version} does not match expected ${SNAPSHOT_VERSION}`,
    });
  }

  // Structural checks (abort on these)
  if (!snapshot.fps || snapshot.fps <= 0) {
    structural.push({ type: "missing_fps", message: "Invalid FPS" });
  }

  if (!snapshot.width || !snapshot.height) {
    structural.push({ type: "missing_canvas", message: "Missing canvas dimensions" });
  }

  if (!snapshot.clips || snapshot.clips.length === 0) {
    structural.push({ type: "missing_clip", message: "No clips to export" });
  }

  // Check for duplicate IDs
  const clipIds = new Set<string>();
  for (const clip of snapshot.clips) {
    if (clipIds.has(clip.id)) {
      structural.push({ type: "duplicate_id", message: `Duplicate clip ID: ${clip.id}` });
    }
    clipIds.add(clip.id);
  }

  // ── Keyframe track canonical-name validation ───────────────────────────
  // Every track must have a known canonical name (or effect.{id}.{param}).
  if (snapshot.keyframesByClip) {
    for (const [clipId, propMap] of Object.entries(snapshot.keyframesByClip)) {
      if (!clipIds.has(clipId)) {
        structural.push({
          type: "missing_clip",
          message: `Keyframes reference non-existent clip: ${clipId}`,
        });
      }
      for (const propName of Object.keys(propMap)) {
        const verdict = classifyKeyframeName(propName);
        if (verdict === "unknown") {
          structural.push({
            type: "unknown_keyframe_property",
            message: `Unknown keyframe property "${propName}" for clip "${clipId}" — not a canonical name`,
            clipId,
          });
        } else if (verdict === "deferred") {
          // Accepted (Phase 1A deferral) but never silent — see DEFERRED_KEYFRAME_NAMES.
          semantic.push({
            type: "deferred_keyframe_property",
            message: `Keyframe track "${propName}" for clip "${clipId}" is a deferred audio/timing property — accepted, but not yet canonicalized (Phase 1A)`,
            clipId,
          });
        }
      }
    }
  }

  // ── Transition validation ──────────────────────────────────────────────
  if (snapshot.transitions) {
    for (const transition of snapshot.transitions) {
      // Outgoing clip must exist
      if (!clipIds.has(transition.outgoingClipId)) {
        structural.push({
          type: "invalid_transition_reference",
          message: `Transition "${transition.id}" references non-existent outgoing clip: ${transition.outgoingClipId}`,
          transitionId: transition.id,
        });
      }
      // Incoming clip must exist if specified (null = edge transition)
      if (transition.incomingClipId && !clipIds.has(transition.incomingClipId)) {
        structural.push({
          type: "invalid_transition_reference",
          message: `Transition "${transition.id}" references non-existent incoming clip: ${transition.incomingClipId}`,
          transitionId: transition.id,
        });
      }
      // Duration must be positive — and not float dust: below half a
      // millisecond (see MIN_TRANSITION_DURATION_MS in transition-overlap.ts,
      // kept literal here to avoid an engine→render import) the native
      // evaluator takes a zero-width Shortened window that formats as
      // duration_ms=0.00.
      if (transition.durationMs < 0.5) {
        semantic.push({
          type: "unknown_transition_kind",
          message: `Transition "${transition.id}" has unplayable duration (${transition.durationMs}ms < 0.5ms) — delete it and re-create with a real duration`,
          transitionId: transition.id,
        });
      }
    }
  }

  // Semantic checks (warn but continue)
  for (const clip of snapshot.clips) {
    // Export guard: never silently drop content the native runtime cannot render.
    if (NON_RENDERABLE_CLIP_TYPES.has(clip.type)) {
      const hidden = isClipHidden(snapshot, clip.id);
      const inExportRange = isClipInExportRange(snapshot, clip);
      if (!hidden && inExportRange) {
        structural.push({
          type: "unsupported_clip_type",
          message:
            `Clip type "${clip.type}" (${clip.id}) cannot be rendered by the native export ` +
            `runtime. Remove it or disable the clip before exporting — the export would ` +
            `otherwise silently drop this content.`,
        });
      } else if (!hidden) {
        semantic.push({
          type: "unsupported_clip_type",
          message:
            `Clip type "${clip.type}" (${clip.id}) is outside the export range and was skipped.`,
          clipId: clip.id,
        });
      }
      continue;
    }

    // Partially supported clip types — warn but continue.
    if (PARTIAL_CLIP_TYPES.has(clip.type)) {
      semantic.push({
        type: "unsupported_clip_type",
        message: `Clip type "${clip.type}" is not fully supported in export`,
        clipId: clip.id,
      });
    }

    // Check for GPU-only effects
    if (clip.appliedEffects?.some(e => e.kind === "extract" || e.kind === "sharpen")) {
      semantic.push({
        type: "unsupported_effect",
        message: "GPU-only effects may not render correctly in Canvas backend",
        clipId: clip.id,
      });
    }

    // Check for missing media
    if ((clip.type === "video" || clip.type === "image") && !clip.details.src) {
      semantic.push({
        type: "missing_font",
        message: `Clip missing source media`,
        clipId: clip.id,
      });
    }

    // ── Legacy field migration verification ─────────────────────────────
    // The snapshot writer (snapshot-canonicalize.ts) must have migrated the
    // legacy details.crop object to cropTop/Right/Bottom/Left fractions.
    if (clip.details.crop && typeof clip.details.crop === "object") {
      structural.push({
        type: "unmigrated_legacy_field",
        message: `Clip "${clip.id}" still has legacy details.crop object — writer migration incomplete`,
        clipId: clip.id,
      });
    }

    // ── Typography validation (Phase 6/7) ───────────────────────────────
    if (clip.type === "text" || clip.type === "caption") {
      validateTypography(clip, structural, semantic);
    }

    // ── Mask validation (Phase 8) ──────────────────────────────────────
    validateMasks(clip, structural, semantic);

    // ── Shape validation (Phase 8) ─────────────────────────────────────
    if (clip.type === "shape") {
      validateShape(clip, structural, semantic);
    }

    // ── Effect parameter validation ─────────────────────────────────────
    if (clip.appliedEffects) {
      for (const effect of clip.appliedEffects) {
        if (!effect.kind || typeof effect.kind !== "string") {
          semantic.push({
            type: "invalid_effect_params",
            message: `Clip "${clip.id}" has an effect with missing or invalid kind`,
            clipId: clip.id,
          });
        }
        if (!effect.params || typeof effect.params !== "object") {
          semantic.push({
            type: "invalid_effect_params",
            message: `Clip "${clip.id}" effect "${effect.kind}" has missing params object`,
            clipId: clip.id,
          });
        }
      }
    }
  }

  return {
    structural,
    semantic,
    valid: structural.length === 0,
  };
}

/** True when the clip's track is hidden or the track itself is not exported. */
function isClipHidden(snapshot: ExportSnapshot, clipId: string): boolean {
  const clip = snapshot.clips.find((c) => c.id === clipId);
  if (!clip) return true;
  const track = snapshot.tracks.find((t) => t.id === clip.trackId);
  if (!track) return true;
  return track.hidden || track.type === "motion-graphic";
}

/** True when the clip's display range intersects the exported frame range. */
function isClipInExportRange(snapshot: ExportSnapshot, clip: ExportSnapshot["clips"][number]): boolean {
  const exportStartMs = (snapshot.startFrame / snapshot.fps) * 1000;
  const exportEndMs = (snapshot.endFrame / snapshot.fps) * 1000;
  return clip.display.to > exportStartMs && clip.display.from < exportEndMs;
}

export function logValidationResult(result: ValidationResult): void {
  if (result.structural.length > 0) {
    console.error(`[SnapshotValidator] Structural errors (export will be aborted):`);
    for (const err of result.structural) {
      console.error(`  - ${err.type}: ${err.message}`);
    }
  }

  if (result.semantic.length > 0) {
    console.warn(`[SnapshotValidator] Semantic warnings (export will continue):`);
    for (const warn of result.semantic) {
      console.warn(`  - ${warn.type}: ${warn.message}${warn.clipId ? ` (clip: ${warn.clipId})` : ""}`);
    }
  }

  if (result.valid) {
    console.log(`[SnapshotValidator] Snapshot is valid`);
  }
}
