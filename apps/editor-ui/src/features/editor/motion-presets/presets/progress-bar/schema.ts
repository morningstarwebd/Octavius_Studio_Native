import { z } from 'zod';

export const progressBarSchema = z.object({
  title: z.string().default('Loading...'),
  startValue: z.number().min(0).max(100).default(0),
  endValue: z.number().min(0).max(100).default(100),
  backgroundColor: z.string().default('#1a1a1a'),
  trackColor: z.string().default('#333333'),
  barColorStart: z.string().default('#10b981'),
  barColorEnd: z.string().default('#34d399'),
  textColor: z.string().default('#ffffff'),
  valueColor: z.string().default('#10b981'),
  showPercent: z.boolean().default(true),
  showShimmer: z.boolean().default(true),
  barHeight: z.number().min(8).max(200).default(24),
  barWidth: z.number().min(200).max(1600).default(600),
  fontFamily: z.string().default('system-ui, sans-serif'),
});

export type ProgressBarProps = z.infer<typeof progressBarSchema>;
