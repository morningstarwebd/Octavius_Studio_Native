import { z } from 'zod';

export const glowingFishLoaderSchema = z.object({
  backgroundColor: z.string().default('#000000'),
  loaderColor: z.string().default('#22d3ee'),
  titleText: z.string().default('Glowing Fish Loader'),
  subtitleText: z.string().default('by Mau Ali on LottieFiles'),
  titleColor: z.string().default('#e2e8f0'),
  subtitleColor: z.string().default('#94a3b8'),
  showCredits: z.boolean().default(true),
  fontFamily: z.string().default('system-ui, -apple-system, Segoe UI, Roboto, sans-serif'),
  titleFontSize: z.number().positive().default(36),
  subtitleFontSize: z.number().positive().default(20),
  entryDurationSeconds: z.number().positive().default(0.9),
  holdDurationSeconds: z.number().positive().default(4.5),
  exitDurationSeconds: z.number().positive().default(0.9),
  showDebugDots: z.boolean().default(false),
});

export type GlowingFishLoaderProps = z.infer<typeof glowingFishLoaderSchema>;
