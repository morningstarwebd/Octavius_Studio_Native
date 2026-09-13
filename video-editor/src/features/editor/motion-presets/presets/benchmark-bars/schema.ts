import { z } from 'zod';

const benchmarkItem = z.object({
  name: z.string(),
  score: z.number(),
  color: z.string(),
});

const benchmarkItemArray = z.array(benchmarkItem);

const defaultData = [
  { name: 'GPT-4o', score: 92, color: '#22d3ee' },
  { name: 'Claude 3.5', score: 88, color: '#a78bfa' },
  { name: 'Gemini 1.5', score: 85, color: '#34d399' },
  { name: 'Llama 3.1', score: 79, color: '#fbbf24' },
  { name: 'Mistral', score: 72, color: '#f472b6' },
];

export const benchmarkBarsSchema = z.object({
  title: z.string().default('AI Benchmark Showdown'),
  subtitle: z.string().default('Overall score across 5 popular models'),
  data: benchmarkItemArray.default(defaultData),
  minScore: z.number().default(0),
  maxScore: z.number().default(100),
  colorBackground: z.string().default('#0b1020'),
  colorText: z.string().default('#ffffff'),
  colorMuted: z.string().default('rgba(255,255,255,0.65)'),
  colorGlassBorder: z.string().default('rgba(255,255,255,0.18)'),
  colorGlassFill: z.string().default('rgba(255,255,255,0.06)'),
  colorAxis: z.string().default('rgba(255,255,255,0.18)'),
  fontFamily: z.string().default('Inter, sans-serif'),
  showValueLabels: z.boolean().default(true),
  staggerDelayFrames: z.number().min(0).max(20).default(6),
  barsStartFrame: z.number().min(0).max(60).default(12),
});

export type BenchmarkBarsProps = z.infer<typeof benchmarkBarsSchema>;
