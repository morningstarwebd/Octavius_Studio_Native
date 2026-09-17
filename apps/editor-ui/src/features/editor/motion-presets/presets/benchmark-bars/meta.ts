export const benchmarkBarsMeta = {
  slug: 'benchmark-bars',
  name: 'Benchmark Bars',
  tags: ['benchmark', 'comparison', 'bar', 'glassmorphism', 'ai'],
  fps: 60,
  durationSeconds: 6,
  variants: [
    { id: 'benchmark-bars-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'benchmark-bars-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'benchmark-bars-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
