import { z } from 'zod';

export const counterStatsSchema = z.object({
  backgroundColor: z.string().default('#0b0d12'),
  accentColor: z.string().default('#fde047'),
  labelColor: z.string().default('#9aa3b2'),
  fontFamily: z.string().default('Inter, sans-serif'),
  countDurationSeconds: z.number().positive().default(2.4),
  staggerSeconds: z.number().nonnegative().default(0.35),
  holdSeconds: z.number().nonnegative().default(1.4),
  exitSeconds: z.number().nonnegative().default(0.6),
  entrySeconds: z.number().nonnegative().default(0.5),
  fontWeight: z.number().int().min(100).max(900).default(800),
  labelWeight: z.number().int().min(100).max(900).default(500),
  metrics: z
    .array(
      z.object({
        label: z.string(),
        target: z.number(),
        prefix: z.string().default(''),
        suffix: z.string().default(''),
        decimals: z.number().int().nonnegative().default(0),
      }),
    )
    .default([
      { label: 'Users', target: 10000, prefix: '', suffix: '', decimals: 0 },
      { label: 'Revenue', target: 50000, prefix: '$', suffix: '', decimals: 0 },
      { label: 'Growth', target: 127, prefix: '', suffix: '%', decimals: 0 },
    ]),
});

export type CounterStatsProps = z.infer<typeof counterStatsSchema>;
