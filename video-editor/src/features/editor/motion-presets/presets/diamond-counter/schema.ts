import { z } from 'zod';

export const diamondCounterSchema = z.object({
  backgroundColor: z.string().default('#000000'),
  diamondFrom: z.string().default('#7a3bff'),
  diamondTo: z.string().default('#c46bff'),
  glowColor: z.string().default('#a060ff'),
  numberColor: z.string().default('#ffffff'),
  fontFamily: z.string().default('Inter, sans-serif'),
  startNumber: z.number().int().min(0).default(1),
  endNumber: z.number().int().min(1).default(50),
  durationSeconds: z.number().positive().default(5),
  fontWeight: z.number().int().min(100).max(900).default(800),
});

export type DiamondCounterProps = z.infer<typeof diamondCounterSchema>;
