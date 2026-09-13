import { TOTAL_DURATION_SECONDS } from './props';

export const glowingFishLoaderMeta = {
  slug: 'glowing-fish-loader',
  name: 'Glowing Fish Loader',
  tags: ['lottie', 'loader', 'loop', 'glowing'],
  durationSeconds: TOTAL_DURATION_SECONDS,
  fps: 60,
  variants: [
    { id: 'glowing-fish-loader-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'glowing-fish-loader-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'glowing-fish-loader-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
