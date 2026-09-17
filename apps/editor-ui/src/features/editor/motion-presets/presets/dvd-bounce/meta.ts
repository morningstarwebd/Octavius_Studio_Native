export const dvdBounceMeta = {
  slug: 'dvd-bounce',
  name: 'DVD Bounce',
  tags: ['2d', 'screensaver', 'bounce', 'logo', 'classic'],
  fps: 60,
  durationSeconds: 8,
  variants: [
    { id: 'dvd-bounce-square',     width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'dvd-bounce-vertical',   width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'dvd-bounce-landscape',  width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
