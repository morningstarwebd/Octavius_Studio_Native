import { z } from 'zod';

export const aiBenchmarkSchema = z.object({
  title: z.string().default('AI Model Benchmark Showdown'),
  subtitle: z.string().default('Head-to-head scores across 5 popular benchmarks'),
  brandAccent: z.string().default('#5eead4'),
  backgroundTop: z.string().default('#0b1020'),
  backgroundBottom: z.string().default('#05070f'),
  showAudioBars: z.boolean().default(true),
});

export type AIBenchmarkProps = z.infer<typeof aiBenchmarkSchema>;
