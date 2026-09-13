import {
  textVanishingWallSchema,
  type TextVanishingWallProps,
} from './schema';

export const defaultTextVanishingWallProps: TextVanishingWallProps =
  textVanishingWallSchema.parse({});
