export const barChartMeta = {
  slug: 'bar-chart',
  name: 'Bar Chart',
  tags: ['chart', 'bar', 'data', 'animation', 'stats'],
  fps: 60,
  durationSeconds: 6,
  variants: [
    { id: 'bar-chart-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'bar-chart-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'bar-chart-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
