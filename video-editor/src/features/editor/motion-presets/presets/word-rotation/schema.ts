import { z } from 'zod';

export const wordRotationSchema = z.object({
  words: z.array(z.string()).default([
    'This is a',
    'Text rotation example',
    'using Remotion!',
  ]),
  colorBackground: z.string().default('#1a1a2e'),
  colorText: z.string().default('#eeeeee'),
  fontWeight: z.number().int().min(100).max(900).default(800),
  wordDurationFrames: z.number().int().positive().default(60),
  fadeInDurationFrames: z.number().int().nonnegative().default(15),
  fadeOutStartFrame: z.number().int().nonnegative().default(45),
  startScale: z.number().positive().default(0.8),
  endScale: z.number().positive().default(1.2),
  blurAmount: z.number().nonnegative().default(10),
});

export type WordRotationProps = z.infer<typeof wordRotationSchema>;
