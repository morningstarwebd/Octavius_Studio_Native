import { benchmarkBarsSchema, type BenchmarkBarsProps } from './schema';

export const defaultBenchmarkBarsProps: BenchmarkBarsProps =
  benchmarkBarsSchema.parse({});
