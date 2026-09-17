export const coloredBarChartMeta = {
  slug: 'colored-bar-chart',
  name: 'Colored Bar Chart',
  tags: ['chart', 'bar', 'data', 'animation', 'stats', 'glow'],
  fps: 60,
  durationSeconds: 6,
  variants: [
    { id: 'colored-bar-chart-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'colored-bar-chart-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'colored-bar-chart-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
