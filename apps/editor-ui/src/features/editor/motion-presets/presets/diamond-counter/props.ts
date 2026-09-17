import { diamondCounterSchema, type DiamondCounterProps } from './schema';

export const defaultDiamondCounterProps: DiamondCounterProps =
  diamondCounterSchema.parse({});
