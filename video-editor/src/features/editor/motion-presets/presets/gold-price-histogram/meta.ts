export const goldPriceHistogramMeta = {
  slug: 'gold-price-histogram',
  name: 'Gold Price Histogram',
  tags: ['chart', 'histogram', 'gold', 'finance', 'data', 'animation', 'stats'],
  fps: 60,
  durationSeconds: 6,
  variants: [
    { id: 'gold-price-histogram-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'gold-price-histogram-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'gold-price-histogram-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
