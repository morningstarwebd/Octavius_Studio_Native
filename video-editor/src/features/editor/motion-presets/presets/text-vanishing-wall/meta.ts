export const textVanishingWallMeta = {
  slug: 'text-vanishing-wall',
  name: 'Text Vanishing Wall',
  tags: ['type', 'perspective', 'printing-press', 'newspaper'],
  fps: 60,
  durationSeconds: 8,
  variants: [
    { id: 'text-vanishing-wall-square',    width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'text-vanishing-wall-vertical',  width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'text-vanishing-wall-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
