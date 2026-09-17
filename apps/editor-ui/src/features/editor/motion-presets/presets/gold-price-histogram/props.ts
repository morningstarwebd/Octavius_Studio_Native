import {
  goldPriceHistogramSchema,
  type GoldPriceHistogramProps,
} from './schema';

export const defaultGoldPriceHistogramProps: GoldPriceHistogramProps =
  goldPriceHistogramSchema.parse({});
