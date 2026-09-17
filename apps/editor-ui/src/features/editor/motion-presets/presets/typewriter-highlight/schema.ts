import { z } from 'zod';

export const typewriterHighlightSchema = z.object({
  fullText: z.string().default('Hello world'),
  highlightWord: z.string().default('world'),
  caretSymbol: z.string().default('\u258C'),
  colorBackground: z.string().default('#FFFFFF'),
  colorText: z.string().default('#000000'),
  colorHighlight: z.string().default('#FFE44D'),
  charFrames: z.number().int().positive().default(3),
  cursorBlinkFrames: z.number().int().positive().default(16),
  highlightDelayFrames: z.number().int().nonnegative().default(10),
  fontWeight: z.number().int().min(100).max(900).default(800),
});

export type TypewriterHighlightProps = z.infer<typeof typewriterHighlightSchema>;
