import { z } from 'zod';

/**
 * DVD Bounce preset.
 *
 * A flat DVD-style logo ricochets across the canvas, changing color
 * on every bounce. There is no rotation. Speed is constant in both
 * axes so the logo eventually hits a corner exactly (the classic
 * DVD screensaver moment).
 *
 * - `speed` is in pixels per frame at 60 fps.
 * - `logoSize` is a fraction of the shorter canvas edge.
 * - `seed` keeps the simulation deterministic for a given frame.
 */
export const dvdBounceSchema = z.object({
  speed: z.number().positive().default(11),
  logoSize: z.number().min(0.05).max(0.6).default(0.22),
  showFlash: z.boolean().default(true),
  showBounceCounter: z.boolean().default(false),
  startOffsetX: z.number().min(0).max(1).default(0.35),
  startOffsetY: z.number().min(0).max(1).default(0.30),
  colorBackground: z.string().default('#000000'),
});

export type DvdBounceProps = z.infer<typeof dvdBounceSchema>;
