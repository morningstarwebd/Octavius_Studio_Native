import { counterStatsSchema, type CounterStatsProps } from './schema';

export const defaultCounterStatsProps: CounterStatsProps =
  counterStatsSchema.parse({});
