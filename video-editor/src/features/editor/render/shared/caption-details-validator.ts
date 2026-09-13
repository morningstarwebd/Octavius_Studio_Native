/**
 * caption-details-validator.ts — Phase 1 enforcement.
 *
 * Contract: unmappable editor properties are NEVER silently ignored. A caption
 * clip whose `details` contains a key absent from the feature registry FAILS
 * validation, so a new editor feature cannot be rendered (or exported)
 * anywhere before it exists in the canonical schema + registry.
 */
import { isRegisteredCaptionFeature } from "./caption-feature-registry";

export interface CaptionValidationResult {
  readonly ok: boolean;
  readonly errors: readonly string[];
  readonly unmappedKeys: readonly string[];
}

/** Ignored structural keys that are part of the clip envelope, not caption
 *  features (handled by the generic clip pipeline). */
const ENVELOPE_KEYS = new Set(["id", "name", "type"]);

/**
 * Validate a caption clip's `details` against the feature registry.
 * Fails on ANY unregistered key.
 */
export function validateCaptionDetails(
  details: Record<string, unknown>
): CaptionValidationResult {
  const errors: string[] = [];
  const unmappedKeys: string[] = [];

  for (const key of Object.keys(details)) {
    if (ENVELOPE_KEYS.has(key)) continue;
    if (isRegisteredCaptionFeature(key)) continue;
    unmappedKeys.push(key);
    errors.push(
      `unmapped caption feature "${key}": not present in the canonical feature ` +
        `registry (specs/canonical-text-schema/feature-registry.json); it cannot be ` +
        `rendered or exported. Register it in the schema + registry first.`
    );
  }

  return { ok: errors.length === 0, errors, unmappedKeys };
}

/**
 * Throw variant for use at the evaluation boundary where a failing caption
 * must hard-stop rather than render degraded.
 */
export function assertCaptionDetailsValid(details: Record<string, unknown>): void {
  const result = validateCaptionDetails(details);
  if (!result.ok) {
    throw new Error(result.errors.join("\n"));
  }
}
