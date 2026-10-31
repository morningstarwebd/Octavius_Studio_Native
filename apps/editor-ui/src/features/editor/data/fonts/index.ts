import type { FontCatalogItem } from "./types";
import { DEFAULT_FONT } from "./default-font";
import { DISPLAY_FONTS } from "./display";
import { HANDWRITING_FONTS } from "./handwriting";
import { MONOSPACE_FONTS } from "./monospace";
import { SERIF_FONTS } from "./serif";
import { SANS_SERIF_FONTS } from "./sans-serif";
import { BUNDLED_FONTS } from "./bundled";

export { DEFAULT_FONT } from "./default-font";
export { BUNDLED_FONTS } from "./bundled";
export { DISPLAY_FONTS } from "./display";
export { HANDWRITING_FONTS } from "./handwriting";
export { MONOSPACE_FONTS } from "./monospace";
export { SERIF_FONTS } from "./serif";
export { SANS_SERIF_FONTS } from "./sans-serif";
export type { FontCatalogItem } from "./types";

export const FONTS: FontCatalogItem[] = [
  ...BUNDLED_FONTS,
  ...DISPLAY_FONTS,
  ...HANDWRITING_FONTS,
  ...MONOSPACE_FONTS,
  ...SERIF_FONTS,
  ...SANS_SERIF_FONTS,
];
