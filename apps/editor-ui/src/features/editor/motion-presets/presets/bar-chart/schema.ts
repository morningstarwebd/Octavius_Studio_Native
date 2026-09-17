import { z } from 'zod';

const monthPrice = z.object({
  month: z.string(),
  price: z.number(),
});

const monthPriceArray = z.array(monthPrice);

const defaultData = [
  { month: 'Jan', price: 2039 },
  { month: 'Feb', price: 2024 },
  { month: 'Mar', price: 2160 },
  { month: 'Apr', price: 2330 },
  { month: 'May', price: 2327 },
  { month: 'Jun', price: 2339 },
  { month: 'Jul', price: 2426 },
  { month: 'Aug', price: 2503 },
  { month: 'Sep', price: 2634 },
  { month: 'Oct', price: 2735 },
  { month: 'Nov', price: 2672 },
  { month: 'Dec', price: 2650 },
];

export const barChartSchema = z.object({
  title: z.string().default('Gold Price 2024'),
  unit: z.string().default('USD per troy ounce'),
  data: monthPriceArray.default(defaultData),
  minPrice: z.number().default(1900),
  maxPrice: z.number().default(2800),
  yAxisSteps: z.array(z.number()).default([1900, 2100, 2300, 2500, 2700]),
  colorBackground: z.string().default('#0a0a0a'),
  colorBar: z.string().default('#D4AF37'),
  colorText: z.string().default('#ffffff'),
  colorMuted: z.string().default('#888888'),
  colorAxis: z.string().default('#333333'),
  fontFamily: z.string().default('Inter, sans-serif'),
  showValueLabels: z.boolean().default(true),
  staggerDelayFrames: z.number().min(0).max(20).default(5),
  barsStartFrame: z.number().min(0).max(60).default(10),
});

export type BarChartProps = z.infer<typeof barChartSchema>;
