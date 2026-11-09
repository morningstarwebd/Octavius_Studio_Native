// Split module entry point (mechanical restructure — public API unchanged).
/**
 * color-controls.tsx – Shared color grading UI components
 *
 * Extracted from lumetri-color-panel.tsx for reuse in both
 * the per-clip Lumetri panel and the global Color Workspace.
 *
 * Components: SubSection, ControlRow, ColorWheel, RangeSlider
 */

// ───────────────────────────────────────── SubSection ─────────────────────────────────────────
export {
	SubSection,
	ControlRow,
} from "./part_01";
export { ColorWheel } from "./part_02";
export { RangeSlider } from "./part_03";
export { AmountSlider } from "./part_04";
