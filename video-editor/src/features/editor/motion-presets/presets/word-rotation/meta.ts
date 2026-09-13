export const wordRotationMeta = {
  slug: 'word-rotation',
  name: 'Word Rotation',
  tags: ['text', 'rotation', 'fade', 'blur'],
  fps: 60,
  durationSeconds: 6,
  variants: [
    { id: 'word-rotation-square',    width: 1080, height: 1080, label: 'Square 1:1' },
    { id: 'word-rotation-vertical',  width: 1080, height: 1920, label: 'Vertical 9:16' },
    { id: 'word-rotation-landscape', width: 1920, height: 1080, label: 'Landscape 16:9' },
  ],
} as const;
