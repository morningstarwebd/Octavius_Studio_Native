import { TOTAL_DURATION_SECONDS } from './props';

export const connectedNodesMeta = {
  slug: 'connected-nodes',
  name: 'Connected Nodes',
  tags: ['minimal', 'gradient', 'loop', 'elegant'],
  durationSeconds: TOTAL_DURATION_SECONDS,
  fps: 60,
  variants: [
    { id: 'connected-nodes-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'connected-nodes-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'connected-nodes-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
