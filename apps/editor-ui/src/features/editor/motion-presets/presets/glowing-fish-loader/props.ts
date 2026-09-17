import { glowingFishLoaderSchema, type GlowingFishLoaderProps } from './schema';

export const defaultGlowingFishLoaderProps: GlowingFishLoaderProps = glowingFishLoaderSchema.parse({});
export const TOTAL_DURATION_SECONDS =
  defaultGlowingFishLoaderProps.entryDurationSeconds +
  defaultGlowingFishLoaderProps.holdDurationSeconds +
  defaultGlowingFishLoaderProps.exitDurationSeconds;
