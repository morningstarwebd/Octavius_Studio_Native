import { z } from 'zod';

/**
 * Editable surface for the Living Silhouette preset.
 *
 * The schema is the contract between the asset and the editor — anything
 * a viewer could reasonably want to change lives here. Defaults match the
 * reference image's emotional direction (fragile, lonely, observational).
 */
export const livingSilhouetteSchema = z.object({
  // ---- Figure ----
  figureScale: z.number().min(0.5).max(2).default(1.0),
  figureOffsetX: z.number().min(-0.2).max(0.2).default(0.0),
  figureOffsetY: z.number().min(-0.2).max(0.2).default(0.0),
  figureRotation: z.number().min(-15).max(15).default(0),
  figureOpacity: z.number().min(0).max(1).default(1.0),
  inkColor: z.string().default('#0a0a0a'),

  // ---- Stroke behavior ----
  strokeDensity: z.number().min(0.4).max(1.4).default(1.0),
  strokeThickness: z.number().min(0.4).max(3.0).default(1.0),
  redrawSpeed: z.number().min(0).max(2).default(0.8),
  jitterIntensity: z.number().min(0).max(2).default(0.7),
  reconstructionSpeed: z.number().min(0).max(2).default(0.6),
  edgeInstability: z.number().min(0).max(2).default(1.0),
  redrawFrequency: z.number().min(0).max(2).default(1.0),
  dissolveFrequency: z.number().min(0).max(2).default(0.6),

  // ---- Idle motion ----
  swaySpeed: z.number().min(0).max(2).default(0.4),
  breathingIntensity: z.number().min(0).max(2).default(0.6),
  instabilityAmount: z.number().min(0).max(2).default(1.0),
  headDriftAmount: z.number().min(0).max(2).default(0.5),

  // ---- Texture ----
  paperGrain: z.number().min(0).max(2).default(0.9),
  charcoalAmount: z.number().min(0).max(2).default(0.7),
  inkBleed: z.number().min(0).max(2).default(0.5),
  noiseIntensity: z.number().min(0).max(2).default(0.6),

  // ---- Camera ----
  zoomSpeed: z.number().min(0).max(2).default(0.4),
  driftSpeed: z.number().min(0).max(2).default(0.3),
  zoomAmount: z.number().min(0).max(1).default(0.6),
  focusX: z.number().min(-0.2).max(0.2).default(0.0),
  focusY: z.number().min(-0.2).max(0.2).default(0.0),

  // ---- Background ----
  paperColor: z.string().default('#f3eee3'),
  paperBrightness: z.number().min(0.5).max(1.5).default(1.0),
  vignetteAmount: z.number().min(0).max(2).default(0.7),
  atmosphere: z.number().min(0).max(2).default(0.5),

  // ---- Timing (entry/exit) ----
  entryDurationSeconds: z.number().min(0.5).max(8).default(3.0),
  exitDurationSeconds: z.number().min(0.5).max(8).default(3.0),
  holdDurationSeconds: z.number().min(1).max(60).default(7.0),
});

export type LivingSilhouetteProps = z.infer<typeof livingSilhouetteSchema>;