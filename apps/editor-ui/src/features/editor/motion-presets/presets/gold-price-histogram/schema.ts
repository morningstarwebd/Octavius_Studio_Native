import { z } from 'zod';

const monthPrice = z.object({
  month: z.string(),
  price: z.number(),
});

const monthPriceArray = z.array(monthPrice);

// Monthly USD/troy ounce gold price averages for 2024.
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

export const goldPriceHistogramSchema = z.object({
  title: z.string().default('Gold Price 2024'),
  unit: z.string().default('USD per troy ounce'),
  data: monthPriceArray.default(defaultData),
  // Bin edges for the histogram, in price units.
  binEdges: z.array(z.number()).default([2000, 2100, 2200, 2300, 2400, 2500, 2600, 2700, 2800]),
  colorBackground: z.string().default('#0a0a0a'),
  colorBar: z.string().default('#D4AF37'),
  colorBarAccent: z.string().default('#F5D36E'),
  colorText: z.string().default('#ffffff'),
  colorMuted: z.string().default('#888888'),
  colorAxis: z.string().default('#333333'),
  colorGrid: z.string().default('#222222'),
  fontFamily: z.string().default('Inter, sans-serif'),
  showValueLabels: z.boolean().default(true),
  showGrid: z.boolean().default(true),
  yAxisSteps: z.array(z.number()).default([0, 1, 2, 3, 4]),
  staggerDelayFrames: z.number().min(0).max(20).default(6),
  barsStartFrame: z.number().min(0).max(60).default(10),
});

export type GoldPriceHistogramProps = z.infer<typeof goldPriceHistogramSchema>;
