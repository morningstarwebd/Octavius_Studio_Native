/**
 * Metadata for the Living Silhouette preset.
 *
 * Aspect variants are exposed as separate compositions in Root.tsx so each
 * format gets dedicated framing logic (per the spec) without the
 * "single canvas scaled" anti-pattern.
 */
export const livingSilhouetteMeta = {
  slug: 'living-silhouette',
  name: 'Living Silhouette',
  tags: ['documentary', 'hand-drawn', 'sketch', 'figure', 'atmospheric'],
  fps: 60,
  durationSeconds: 13,
  variants: [
    { id: 'living-silhouette-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'living-silhouette-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'living-silhouette-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;