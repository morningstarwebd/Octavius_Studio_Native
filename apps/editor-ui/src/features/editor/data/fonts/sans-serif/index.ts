import type { FontCatalogItem } from "../types";
import { SANS_SERIF_FONTS_PART_1 } from "./part-1";
import { SANS_SERIF_FONTS_PART_2 } from "./part-2";
import { SANS_SERIF_FONTS_PART_3 } from "./part-3";
import { SANS_SERIF_FONTS_PART_4 } from "./part-4";
import { SANS_SERIF_FONTS_PART_5 } from "./part-5";

export const SANS_SERIF_FONTS: FontCatalogItem[] = [
  ...SANS_SERIF_FONTS_PART_1,
  ...SANS_SERIF_FONTS_PART_2,
  ...SANS_SERIF_FONTS_PART_3,
  ...SANS_SERIF_FONTS_PART_4,
  ...SANS_SERIF_FONTS_PART_5,
];
