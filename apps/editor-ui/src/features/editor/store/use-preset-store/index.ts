// Split module entry point (mechanical restructure — public API unchanged).
/**
 * use-preset-store.ts
 * Effect Preset Management System
 * 
 * Features:
 * - Save custom presets to localStorage
 * - Load/apply presets
 * - Built-in default presets
 * - JSON export/import
 * - Preset categorization (favorites, recent)
 */

/**
 * Effect Preset Interface
 * Represents a saved effect configuration
 */
export {
	DEFAULT_PRESETS,
	getDefaultPresetsForEffect,
} from "./part_01";
export type {
	EffectPreset,
	PresetExportData,
} from "./part_01";
export {
	usePresetStore,
	useEffectWithPresets,
} from "./part_02";
