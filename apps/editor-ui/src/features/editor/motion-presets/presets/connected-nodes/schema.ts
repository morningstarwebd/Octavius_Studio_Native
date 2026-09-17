import { z } from 'zod';

export const connectedNodesSchema = z.object({
  centerColor: z.string().default('#f7f7f8'),
  edgeColor: z.string().default('#1a1a1d'),
  dotColor: z.string().default('#0a0a0a'),
  curveColor: z.string().default('#0a0a0a'),
  playColor: z.string().default('#ffffff'),
  playButtonGlow: z.string().default('rgba(255,255,255,0.85)'),
  entryDurationSeconds: z.number().positive().default(1.2),
  holdDurationSeconds: z.number().positive().default(4.0),
  exitDurationSeconds: z.number().positive().default(0.8),
  loop: z.boolean().default(true),
  pulseSpeed: z.number().positive().default(1.0),
  fontFamily: z.string().default('system-ui, -apple-system, Segoe UI, Roboto, sans-serif'),
});

export type ConnectedNodesProps = z.infer<typeof connectedNodesSchema>;
