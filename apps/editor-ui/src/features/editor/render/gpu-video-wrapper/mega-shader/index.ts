export { VERTEX_SHADER } from "./vertex";
import { UNIFORMS } from "./uniforms";
import { COLOR_SPACE } from "./color-space";
import { CURVES_LUT } from "./curves-lut";
import { MASK_HELPERS } from "./mask-helpers";
import { MAIN_PRE_PASS } from "./main-pre-pass";
import { MAIN_CREATIVE } from "./main-creative";
import { MAIN_POST_PASS } from "./main-post-pass";

export const FRAGMENT_SHADER = [
  UNIFORMS,
  COLOR_SPACE,
  CURVES_LUT,
  MASK_HELPERS,
  MAIN_PRE_PASS,
  MAIN_CREATIVE,
  MAIN_POST_PASS,
].join("\n");
