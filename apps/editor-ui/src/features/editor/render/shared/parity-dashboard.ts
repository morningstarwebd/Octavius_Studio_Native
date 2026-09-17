/**
 * render/shared/parity-dashboard.ts — Parity monitoring dashboard
 *
 * Visible in dev mode. Shows Preview vs Export parity status.
 */

// ─── Types ──────────────────────────────────────────────────────────────────

export interface ParityFeature {
  readonly name: string;
  readonly preview: boolean;
  readonly exported: boolean;
  readonly note?: string;
}

export interface ParityDashboard {
  readonly features: readonly ParityFeature[];
  readonly score: number;
}

// ─── Factory ────────────────────────────────────────────────────────────────

export function createParityDashboard(): ParityDashboard {
  const features: ParityFeature[] = [
    { name: "Position", preview: true, exported: true },
    { name: "Scale", preview: true, exported: true },
    { name: "Rotation", preview: true, exported: true },
    { name: "Opacity", preview: true, exported: true },
    { name: "Anchor Point", preview: true, exported: true },
    { name: "Captions", preview: true, exported: true },
    { name: "Typography", preview: true, exported: true },
    { name: "Text Shadow", preview: true, exported: true },
    { name: "Text Stroke", preview: true, exported: true },
    { name: "Effects (CSS)", preview: true, exported: true },
    { name: "Base Filters", preview: true, exported: true },
    { name: "Crop", preview: true, exported: true },
    { name: "Keyframes", preview: true, exported: true },
    { name: "Audio", preview: true, exported: true },
    { name: "Audio Keyframes", preview: true, exported: true },
  ];

  const matching = features.filter(f => f.preview === f.exported).length;
  const score = Math.round((matching / features.length) * 100);

  return { features, score };
}

// ─── Logging ────────────────────────────────────────────────────────────────

export function logParityDashboard(dashboard: ParityDashboard): void {
  console.log(`\n[Parity Dashboard]`);
  console.log("─".repeat(40));

  for (const feature of dashboard.features) {
    const status = feature.preview === feature.exported ? "✅" : "❌";
    const note = feature.note ? ` (${feature.note})` : "";
    console.log(`  ${status} ${feature.name}${note}`);
  }

  console.log("─".repeat(40));
  console.log(`Parity score: ${dashboard.score}%`);
  console.log("─".repeat(40));
}
