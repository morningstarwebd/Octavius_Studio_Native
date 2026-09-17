import { z } from 'zod';

const barItem = z.object({
  label: z.string(),
  value: z.number(),
  color: z.string(),
});

const defaultData = [
  { label: 'Mon', value: 65, color: '#6366f1' },
  { label: 'Tue', value: 85, color: '#8b5cf6' },
  { label: 'Wed', value: 45, color: '#a855f7' },
  { label: 'Thu', value: 95, color: '#d946ef' },
  { label: 'Fri', value: 75, color: '#ec4899' },
];

export const coloredBarChartSchema = z.object({
  data: z.array(barItem).default(defaultData),
  colorBackground: z.string().default('#0a0a0a'),
  colorLabel: z.string().default('#888888'),
  colorValue: z.string().default('#ffffff'),
  fontFamily: z.string().default('system-ui, sans-serif'),
  barWidth: z.number().min(20).max(200).default(80),
  barCornerRadius: z.number().min(0).max(40).default(12),
  glowAlphaHex: z
    .string()
    .length(2)
    .regex(/^[0-9a-fA-F]{2}$/)
    .default('50'),
  staggerDelayFrames: z.number().min(0).max(30).default(10),
  springDamping: z.number().min(1).max(40).default(15),
  springStiffness: z.number().min(10).max(300).default(100),
  showValueLabels: z.boolean().default(true),
});

export type ColoredBarChartProps = z.infer<typeof coloredBarChartSchema>;
