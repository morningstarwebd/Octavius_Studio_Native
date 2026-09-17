import { TOTAL_DURATION_SECONDS } from './props';

export const chessPiecesMeta = {
  slug: 'chess-pieces',
  name: 'Chess Pieces',
  tags: ['glass', 'gradient', 'icon', 'loop', 'elegant'],
  durationSeconds: TOTAL_DURATION_SECONDS,
  fps: 60,
  variants: [
    { id: 'chess-pieces-square', width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'chess-pieces-vertical', width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'chess-pieces-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
