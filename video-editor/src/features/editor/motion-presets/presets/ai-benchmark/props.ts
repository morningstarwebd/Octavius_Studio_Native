import { aiBenchmarkSchema, type AIBenchmarkProps } from './schema';

export const defaultAIBenchmarkProps: AIBenchmarkProps = aiBenchmarkSchema.parse({});
