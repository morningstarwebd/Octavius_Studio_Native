import { z } from 'zod';

export const textVanishingWallSchema = z.object({
  // Optional override of the built-in newspaper line bank. If the
  // string is empty we use the default bank from data.ts.
  customLines: z.string().default(''),
  colorBackground: z.string().default('#F1ECE0'),
  colorText: z.string().default('#0E0E0E'),
  colorAccent: z.string().default('#8B2E1F'),
  fontWeight: z.number().int().min(300).max(900).default(800),
  fontFamily: z
    .string()
    .default('"Playfair Display", "Times New Roman", Georgia, serif'),
});

export type TextVanishingWallProps = z.infer<typeof textVanishingWallSchema>;
