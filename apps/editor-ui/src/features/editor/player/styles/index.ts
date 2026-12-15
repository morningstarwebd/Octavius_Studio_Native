// Split module entry point (mechanical restructure — public API unchanged).
// TXT-003: applyOpacityToColor now lives in render/shared/caption-box-style.ts
// (single owner, mirrors Rust fold_layer_rgba) and is re-exported by part_01.
export {
	calculateMediaStyles,
	calculateTextStyles,
	resolveStrokePaintLayers,
} from "./part_01";
export type { StrokePaintLayer } from "./part_01";
export { resolveSharedTextStyle, SHARED_TEXT_STYLE_DEFAULTS } from "./text-style-defaults";
export type { SharedTextStyle } from "./text-style-defaults";
export { calculateContainerStyles } from "./part_02";
