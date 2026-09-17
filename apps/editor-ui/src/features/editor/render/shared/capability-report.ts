/**
 * render/shared/capability-report.ts — Export capability reporting
 *
 * Before export, show what can/cannot be exported.
 * Clear breakdown: Guaranteed / Approximate / Unsupported.
 */

// ─── Types ──────────────────────────────────────────────────────────────────

export interface CapabilityItem {
  readonly name: string;
  readonly reason?: string;
}

export interface CapabilityReport {
  readonly backend: string;
  readonly guaranteed: readonly CapabilityItem[];
  readonly approximate: readonly CapabilityItem[];
  readonly unsupported: readonly CapabilityItem[];
  readonly estimatedParity: number;
}

// ─── Feature Definitions ────────────────────────────────────────────────────

const CANVAS_FEATURES: CapabilityItem[] = [
  { name: "Brightness" },
  { name: "Contrast" },
  { name: "Blur" },
  { name: "Saturate" },
  { name: "Captions" },
  { name: "Typography" },
  { name: "Text Shadow" },
  { name: "Text Stroke" },
  { name: "Opacity" },
  { name: "Position" },
  { name: "Scale" },
  { name: "Rotation" },
  { name: "Crop" },
  { name: "Audio" },
  { name: "Keyframes" },
];

const APPROXIMATE_FEATURES: CapabilityItem[] = [
  { name: "Masks", reason: "Simplified clip-path only" },
  { name: "Blend Modes", reason: "Limited Canvas support" },
  { name: "Gradients", reason: "CSS gradients only" },
];

const UNSUPPORTED_FEATURES: CapabilityItem[] = [
  { name: "Extract", reason: "GPU only" },
  { name: "Glow", reason: "GPU only" },
  { name: "Sharpen", reason: "GPU only" },
  { name: "Vignette", reason: "GPU only" },
  { name: "Lens Distortion", reason: "GPU only" },
  { name: "Lumetri Color", reason: "GPU only" },
  { name: "WebGL Transitions", reason: "GPU only" },
];

// ─── Factory ────────────────────────────────────────────────────────────────

export function generateCapabilityReport(
  backend: "exportCanvas" | "exportWebGL" = "exportCanvas"
): CapabilityReport {
  const guaranteed = CANVAS_FEATURES;
  const approximate = APPROXIMATE_FEATURES;
  const unsupported = backend === "exportCanvas" ? UNSUPPORTED_FEATURES : [];

  const total = guaranteed.length + approximate.length + unsupported.length;
  const supported = guaranteed.length + approximate.length;
  const estimatedParity = Math.round((supported / total) * 100);

  return {
    backend,
    guaranteed,
    approximate,
    unsupported,
    estimatedParity,
  };
}

// ─── Logging ────────────────────────────────────────────────────────────────

export function logCapabilityReport(report: CapabilityReport): void {
  console.log(`\n[Export Capability Report]`);
  console.log(`Backend: ${report.backend}`);
  console.log("─".repeat(40));

  console.log(`\n✅ Guaranteed (${report.guaranteed.length}):`);
  for (const feature of report.guaranteed) {
    console.log(`   ${feature.name}`);
  }

  console.log(`\n⚠️  Approximate (${report.approximate.length}):`);
  for (const feature of report.approximate) {
    console.log(`   ${feature.name} — ${feature.reason}`);
  }

  console.log(`\n❌ Unsupported (${report.unsupported.length}):`);
  for (const feature of report.unsupported) {
    console.log(`   ${feature.name} — ${feature.reason}`);
  }

  console.log("─".repeat(40));
  console.log(`Estimated parity: ${report.estimatedParity}%`);
  console.log("─".repeat(40));
}
