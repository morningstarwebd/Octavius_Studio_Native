/**
 * Render capability registry.
 *
 * Validates before rendering starts, not mid-render.
 * Catches unsupported features (e.g., WebGL effects in Canvas export)
 * before any frames are rendered.
 */

import type { EvaluatedScene } from "./evaluated-scene";

export interface CapabilityCheck {
  readonly feature: string;
  readonly supported: boolean;
  readonly reason?: string;
}

/**
 * Validate that all features in the scene are supported by the target renderer.
 */
export function validateExportCapabilities(scene: EvaluatedScene): CapabilityCheck[] {
  const checks: CapabilityCheck[] = [];

  for (const clip of scene.clips) {
    for (const step of clip.effects.steps) {
      if (step.execution === "webgl") {
        checks.push({
          feature: `Effect: ${step.kind} (on clip ${clip.clipId})`,
          supported: false,
          reason: "WebGL effects not yet supported in Canvas export",
        });
      }
    }
  }

  return checks;
}

/**
 * Throw if any capabilities are unsupported.
 */
export function assertAllCapabilitiesSupported(scene: EvaluatedScene): void {
  const checks = validateExportCapabilities(scene);
  const unsupported = checks.filter((c) => !c.supported);
  if (unsupported.length > 0) {
    throw new Error(
      `Export cannot proceed. Unsupported features:\n` +
        unsupported.map((c) => `  - ${c.feature}: ${c.reason}`).join("\n"),
    );
  }
}
