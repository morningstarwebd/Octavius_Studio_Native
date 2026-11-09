// Split module entry point (mechanical restructure — public API unchanged).
// Apply per-layer opacity to a color string. Accepts #rgb, #rrggbb, rgb(...),
// or rgba(...). Multiplies any existing alpha (like the native fold_layer_rgba)
// so `rgba(0,0,0,0.75)` with layer opacity 0.5 → 0.375, not 0.5. hex/rgb have
// no existing alpha so they become exactly `o`.
export {
	calculateMediaStyles,
	calculateTextStyles,
} from "./part_01";
export { calculateContainerStyles } from "./part_02";
