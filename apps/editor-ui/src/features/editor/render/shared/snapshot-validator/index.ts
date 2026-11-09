// Split module entry point (mechanical restructure — public API unchanged).
/**
 * render/shared/snapshot-validator.ts — Snapshot validation
 *
 * The permanent architectural stage between snapshot creation and evaluation
 * (Phase 1.5). Validates internal consistency — never modifies rendering
 * behavior, only validates and reports, so evaluation can assume "the
 * snapshot is internally consistent."
 *
 * Two levels: Structural (abort) and Semantic (warn).
 * Invalid snapshots should not render.
 */

// ─── Types ──────────────────────────────────────────────────────────────────
export {
	DEFERRED_KEYFRAME_NAMES,
	classifyKeyframeName,
} from "./part_01";
export type {
	StructuralError,
	SemanticWarning,
	ValidationResult,
	KeyframeNameVerdict,
} from "./part_01";
export {
	validateSnapshot,
	logValidationResult,
} from "./part_02";
