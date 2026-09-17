import { z } from 'zod';

export const chessPiecesSchema = z.object({
  backgroundTop: z.string().default('#1a1138'),
  backgroundBottom: z.string().default('#0a0518'),
  cardColor: z.string().default('#1f1547'),
  cardBorder: z.string().default('#c8b6ff'),
  pieceColor: z.string().default('#f5f1ff'),
  pieceGlow: z.string().default('rgba(200, 182, 255, 0.85)'),
  accentColor: z.string().default('#8a6dff'),
  cycleDurationSeconds: z.number().positive().default(1.4),
  entryDurationSeconds: z.number().positive().default(1.0),
  holdDurationSeconds: z.number().positive().default(6.0),
  exitDurationSeconds: z.number().positive().default(0.8),
  loop: z.boolean().default(true),
  pulseSpeed: z.number().positive().default(1.0),
  showLabel: z.boolean().default(true),
  fontFamily: z.string().default('system-ui, -apple-system, Segoe UI, Roboto, sans-serif'),
});

export type ChessPiecesProps = z.infer<typeof chessPiecesSchema>;
