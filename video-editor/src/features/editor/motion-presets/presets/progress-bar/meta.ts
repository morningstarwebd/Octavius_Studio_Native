export const progressBarMeta = {
  slug: 'progress-bar',
  name: 'Progress Bar',
  tags: ['progress', 'loading', 'counter', 'ui'],
  fps: 60,
  durationSeconds: 5,
  variants: [
    { id: 'progress-bar-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'progress-bar-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'progress-bar-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
