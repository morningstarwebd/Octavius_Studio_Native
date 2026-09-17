import { z } from 'zod';

export const createdForSchema = z.object({
  prefix: z.string().default('Created for'),
  words: z.array(z.string()).default(['Creators', 'Marketers', 'Developers', 'Everyone']),
  colorBackground: z.string().default('#0b0d12'),
  colorText: z.string().default('#7b92c1'),
  prefixFontSize: z.number().positive().default(80),
  wordFontSize: z.number().positive().default(80),
  prefixWeight: z.number().int().min(100).max(900).default(300),
  wordWeight: z.number().int().min(100).max(900).default(700),
  wordGap: z.number().nonnegative().default(20),
  holdDuration: z.number().int().nonnegative().default(32),
  flipDuration: z.number().int().positive().default(18),
  blurAmount: z.number().nonnegative().default(6),
  fontFamily: z.string().default('Inter, sans-serif'),
  loop: z.boolean().default(true),
});

export type CreatedForProps = z.infer<typeof createdForSchema>;
