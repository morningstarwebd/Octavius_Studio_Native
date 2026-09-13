import { wordRotationSchema, type WordRotationProps } from './schema';

export const defaultWordRotationProps: WordRotationProps =
  wordRotationSchema.parse({});
